//! A module's stack, held to an allowance that every computer counts the same.
//!
//! A module's calls nest on the computer's own stack (interpreted, on Pulley's), each in a frame
//! whose size is the compiler's: the same calls take more of it on one processor than on another.
//! A module nesting its calls as deep as wasmtime lets it would be stopped on one computer and not
//! on another, and the battle would come apart. So before it is compiled, every function of it
//! that calls others is made to count what it may take: as it starts, it adds its frame at the
//! most a compiler lays one out ([`SLOT_BYTES`] for each of its parameters and locals and for each
//! value its operand stack holds at the most, and [`FRAME_SLOTS`] for the frame itself) to its
//! instance's count, and it takes that off again as it returns. Past [`STACK_SLOTS`], the module
//! stops, at the same call on every computer, in a function of its own named [`TOO_DEEP`].
//! wasmtime's own limit ([`STACK_BYTES`]) lies well beyond what the counts allow.
//!
//! A function that calls none (a leaf) and takes little ([`FREE_LEAF`]) is left as it was: a leaf
//! is the innermost frame, so at most one such frame is on the stack beyond the counts. A store
//! holds at most [`MAX_INSTANCES`] instances, each counting its own frames, so all of them
//! together keep within that many allowances.

use wasm_encoder::reencode::{self, Reencode, ReencodeComponent};
use wasm_encoder::{BlockType, CodeSection, ComponentSectionId, ConstExpr, Function, FunctionSection, GlobalSection, GlobalType, Instruction, Module, ModuleSection, NameMap, NameSection, RawSection, SectionId, TypeSection, ValType};
use wasmparser::{CompositeInnerType, FuncValidatorAllocations, Operator, Parser, Payload, TypeRef, ValidPayload, Validator, WasmFeatures};

/// The computer's stack a module's calls may take at the most (wasmtime's own limit).
pub const STACK_BYTES: usize = 2 << 20;
/// What a slot of a frame may take: a vector's 16 bytes (a smaller value spilled takes 8).
pub const SLOT_BYTES: usize = 16;
/// A frame's own slots besides its values: the return address, the frame pointer and the
/// registers a call keeps (aarch64's take 160 bytes, Pulley's 144, x86-64's 56), and room.
pub const FRAME_SLOTS: u32 = 16;
/// The most instances a module's store may hold (a component made by the kit's tools has three).
pub const MAX_INSTANCES: usize = 4;
/// The slots an instance's frames may take together: three quarters of [`STACK_BYTES`] shared
/// among [`MAX_INSTANCES`] (the rest is room for a leaf, for wasmtime's own frames between a
/// module's and for frames laid out larger than counted).
pub const STACK_SLOTS: u32 = (STACK_BYTES / 4 * 3 / MAX_INSTANCES / SLOT_BYTES) as u32;
/// The most slots a leaf may take and not be counted.
pub const FREE_LEAF: u32 = 256;
/// The function a module stops in when its calls nest past the allowance.
pub const TOO_DEEP: &str = "ta-reborn: past the stack allowance";
/// Why a component whose core module has a start function is refused: no code of a module runs
/// before its `init`.
pub const NO_START: &str = "a core module with a start function, which would run as it is instantiated: a computer player's code runs from its `init` on";

/// The component in `component`, every core module's functions counting their frames against
/// `slots` an instance.
pub fn count_frames(component: &[u8], slots: u32) -> Result<Vec<u8>, String> {
    if !Parser::is_component(component) {
        return Err("not a component".into());
    }
    let mut out = wasm_encoder::Component::new();
    Counter { slots, plan: None }.parse_component(&mut out, Parser::new(0), component).map_err(|e| e.to_string())?;
    Ok(out.finish())
}

/// What a module's functions take and how they count it, worked out before it is written again.
#[derive(Default)]
struct Plan {
    /// The defined functions' costs in slots (0: not counted), and their results.
    costs: Vec<u32>,
    results: Vec<Vec<wasmparser::ValType>>,
    /// Whether it has globals, and names, of its own.
    has_globals: bool,
    has_names: bool,
    /// The count's global, the function that stops the module, and that function's type.
    counter: u32,
    stop: u32,
    stop_type: u32,
    /// The types added for bodies of more than one result, after the stopping function's.
    block_types: Vec<Vec<wasmparser::ValType>>,
    /// The next function body to write, and whether the count's global is written.
    next_body: usize,
    counter_written: bool,
}

impl Plan {
    /// How the module's functions count their frames, when any must: the module read and its
    /// functions checked as a validator does, every operand stack's height measured.
    fn make(module: &[u8], slots: u32) -> Result<Option<Plan>, String> {
        let err = |e: wasmparser::BinaryReaderError| e.to_string();
        let mut validator = Validator::new_with_features(WasmFeatures::all());
        let mut allocations = FuncValidatorAllocations::default();
        let mut plan = Plan::default();
        let mut types: Vec<Option<Vec<wasmparser::ValType>>> = Vec::new();
        let mut func_types: Vec<u32> = Vec::new();
        let (mut imported_funcs, mut imported_globals, mut defined_globals) = (0u32, 0u32, 0u32);
        for payload in Parser::new(0).parse_all(module) {
            let payload = payload.map_err(err)?;
            match &payload {
                Payload::TypeSection(section) => {
                    for group in section.clone() {
                        for t in group.map_err(err)?.types() {
                            types.push(match &t.composite_type.inner {
                                CompositeInnerType::Func(f) => Some(f.results().to_vec()),
                                _ => None,
                            });
                        }
                    }
                }
                Payload::ImportSection(section) => {
                    for import in section.clone().into_imports() {
                        match import.map_err(err)?.ty {
                            TypeRef::Func(_) | TypeRef::FuncExact(_) => imported_funcs += 1,
                            TypeRef::Global(_) => imported_globals += 1,
                            _ => {}
                        }
                    }
                }
                Payload::FunctionSection(section) => {
                    for t in section.clone() {
                        func_types.push(t.map_err(err)?);
                    }
                }
                Payload::GlobalSection(section) => {
                    plan.has_globals = true;
                    defined_globals = section.count();
                }
                Payload::CustomSection(section) if section.name() == "name" => plan.has_names = true,
                // (A start function would run as the module is instantiated, before `init`: then
                // the fuel used is the compiler's, the pages of its memory laid out as each lays
                // them, and what it saw of it would differ from computer to computer.)
                Payload::StartSection { .. } => return Err(NO_START.into()),
                _ => {}
            }
            if let ValidPayload::Func(func, body) = validator.payload(&payload).map_err(err)? {
                let mut v = func.into_validator(std::mem::take(&mut allocations));
                v.read_locals(&mut body.get_binary_reader()).map_err(err)?;
                let mut ops = body.get_operators_reader().map_err(err)?;
                let (mut height, mut calls) = (0u32, false);
                while !ops.eof() {
                    let offset = ops.original_position();
                    let op = ops.read().map_err(err)?;
                    calls |= matches!(
                        op,
                        Operator::Call { .. } | Operator::CallIndirect { .. } | Operator::CallRef { .. } | Operator::ReturnCall { .. } | Operator::ReturnCallIndirect { .. } | Operator::ReturnCallRef { .. }
                    );
                    v.op(offset, &op).map_err(err)?;
                    height = height.max(v.operand_stack_height());
                }
                ops.finish().map_err(err)?;
                // (Its parameters are among its locals.)
                let cost = v.len_locals().saturating_add(height).saturating_add(FRAME_SLOTS);
                // (A frame larger than the whole allowance stops the module as it is called.)
                plan.costs.push(if !calls && cost <= FREE_LEAF { 0 } else { cost.min(slots.saturating_add(1)) });
                allocations = v.into_allocations();
            }
        }
        if plan.costs.iter().all(|&c| c == 0) {
            return Ok(None);
        }
        plan.results = func_types.iter().map(|&t| types.get(t as usize).cloned().flatten().unwrap_or_default()).collect();
        plan.counter = imported_globals + defined_globals;
        plan.stop = imported_funcs + plan.costs.len() as u32;
        plan.stop_type = types.len() as u32;
        for (results, &cost) in plan.results.iter().zip(&plan.costs) {
            if cost > 0 && results.len() > 1 && !plan.block_types.contains(results) {
                plan.block_types.push(results.clone());
            }
        }
        Ok(Some(plan))
    }
}

/// Writes a component again, its core modules counting their frames (by a [`Plan`] each).
struct Counter {
    slots: u32,
    plan: Option<Plan>,
}

type Error = reencode::Error<String>;

/// The count's global: an `i32` from 0.
fn add_counter(globals: &mut GlobalSection) {
    globals.global(GlobalType { val_type: ValType::I32, mutable: true, shared: false }, &ConstExpr::i32_const(0));
}

/// The stopping function's name, alone.
fn stop_names(stop: u32) -> NameMap {
    let mut functions = NameMap::new();
    functions.append(stop, TOO_DEEP);
    functions
}

/// A name subsection's id (they come in its order).
fn subsection_id(name: &wasmparser::Name<'_>) -> u8 {
    use wasmparser::Name as N;
    match name {
        N::Module { .. } => 0,
        N::Function(_) => 1,
        N::Local(_) => 2,
        N::Label(_) => 3,
        N::Type(_) => 4,
        N::Table(_) => 5,
        N::Memory(_) => 6,
        N::Global(_) => 7,
        N::Element(_) => 8,
        N::Data(_) => 9,
        N::Field(_) => 10,
        N::Tag(_) => 11,
        N::Unknown { ty, .. } => *ty,
    }
}

impl Counter {
    /// A counted function's start: its frame added to the count, and the module stopped past the
    /// allowance.
    fn enter(&self, f: &mut Function, plan: &Plan, cost: u32) {
        for i in [
            Instruction::GlobalGet(plan.counter),
            Instruction::I32Const(cost as i32),
            Instruction::I32Add,
            Instruction::GlobalSet(plan.counter),
            Instruction::GlobalGet(plan.counter),
            Instruction::I32Const(self.slots as i32),
            Instruction::I32GtU,
            Instruction::If(BlockType::Empty),
            Instruction::Call(plan.stop),
            Instruction::End,
        ] {
            f.instruction(&i);
        }
    }

    /// A counted function's way out: its frame taken off the count.
    fn leave(f: &mut Function, plan: &Plan, cost: u32) {
        for i in [Instruction::GlobalGet(plan.counter), Instruction::I32Const(cost as i32), Instruction::I32Sub, Instruction::GlobalSet(plan.counter)] {
            f.instruction(&i);
        }
    }

    /// A counted function's body: its frame counted as it starts, and taken off the count however
    /// it ends.
    fn counted_body(&mut self, code: &mut CodeSection, func: wasmparser::FunctionBody<'_>, plan: &Plan, i: usize, cost: u32) -> Result<(), Error> {
        let block = match plan.results[i].as_slice() {
            [] => BlockType::Empty,
            [t] => BlockType::Result(self.val_type(*t)?),
            many => {
                let at = plan.block_types.iter().position(|r| r == many).ok_or_else(|| Error::UserError("a body's type was not added".into()))?;
                BlockType::FunctionType(plan.stop_type + 1 + at as u32)
            }
        };
        let mut f = self.new_function_with_parsed_locals(&func)?;
        self.enter(&mut f, plan, cost);
        // The body in a block of the function's results: a branch out of the function ends the
        // block instead, and the frame comes off the count after it.
        f.instruction(&Instruction::Block(block));
        let mut ops = func.get_operators_reader()?;
        while !ops.eof() {
            let op = ops.read()?;
            if ops.eof() {
                // The body's own end: the block's, the count, the function's.
                f.instruction(&Instruction::End);
                Counter::leave(&mut f, plan, cost);
                f.instruction(&Instruction::End);
                break;
            }
            match op {
                Operator::Return => {
                    Counter::leave(&mut f, plan, cost);
                    f.instruction(&Instruction::Return);
                }
                // (A tail call's frame takes this one's place: this one's comes off first.)
                op @ (Operator::ReturnCall { .. } | Operator::ReturnCallIndirect { .. } | Operator::ReturnCallRef { .. }) => {
                    Counter::leave(&mut f, plan, cost);
                    let i = self.instruction(op)?;
                    f.instruction(&i);
                }
                op => {
                    let i = self.instruction(op)?;
                    f.instruction(&i);
                }
            }
        }
        code.function(&f);
        Ok(())
    }
}

impl Reencode for Counter {
    type Error = String;

    fn parse_type_section(&mut self, types: &mut TypeSection, section: wasmparser::TypeSectionReader<'_>) -> Result<(), Error> {
        reencode::utils::parse_type_section(self, types, section)?;
        if let Some(blocks) = self.plan.as_ref().map(|p| p.block_types.clone()) {
            types.ty().function([], []);
            for results in blocks {
                let results = results.into_iter().map(|t| self.val_type(t)).collect::<Result<Vec<_>, _>>()?;
                types.ty().function([], results);
            }
        }
        Ok(())
    }

    fn parse_function_section(&mut self, functions: &mut FunctionSection, section: wasmparser::FunctionSectionReader<'_>) -> Result<(), Error> {
        reencode::utils::parse_function_section(self, functions, section)?;
        if let Some(plan) = &self.plan {
            functions.function(plan.stop_type);
        }
        Ok(())
    }

    fn parse_global_section(&mut self, globals: &mut GlobalSection, section: wasmparser::GlobalSectionReader<'_>) -> Result<(), Error> {
        reencode::utils::parse_global_section(self, globals, section)?;
        if let Some(plan) = &mut self.plan {
            add_counter(globals);
            plan.counter_written = true;
        }
        Ok(())
    }

    fn intersperse_section_hook(&mut self, module: &mut Module, _after: Option<SectionId>, before: Option<SectionId>) -> Result<(), Error> {
        let Some(plan) = &mut self.plan else { return Ok(()) };
        // A module with no globals of its own is given a section for the count where one goes:
        // before its exports, start, elements, data count, code and data.
        let past_globals = matches!(before, None | Some(SectionId::Export | SectionId::Start | SectionId::Element | SectionId::DataCount | SectionId::Code | SectionId::Data));
        if !plan.has_globals && !plan.counter_written && past_globals {
            let mut globals = GlobalSection::new();
            add_counter(&mut globals);
            module.section(&globals);
            plan.counter_written = true;
        }
        // A module with no names is given the stopping function's, at its end.
        if before.is_none() && !plan.has_names {
            let mut names = NameSection::new();
            names.functions(&stop_names(plan.stop));
            module.section(&names);
        }
        Ok(())
    }

    fn parse_code_section(&mut self, code: &mut CodeSection, section: wasmparser::CodeSectionReader<'_>) -> Result<(), Error> {
        reencode::utils::parse_code_section(self, code, section)?;
        if self.plan.is_some() {
            let mut stop = Function::new([]);
            stop.instruction(&Instruction::Unreachable);
            stop.instruction(&Instruction::End);
            code.function(&stop);
        }
        Ok(())
    }

    fn parse_function_body(&mut self, code: &mut CodeSection, func: wasmparser::FunctionBody<'_>) -> Result<(), Error> {
        let Some(mut plan) = self.plan.take() else { return reencode::utils::parse_function_body(self, code, func) };
        let i = plan.next_body;
        plan.next_body += 1;
        let cost = plan.costs.get(i).copied().unwrap_or(0);
        let written = if cost == 0 { reencode::utils::parse_function_body(self, code, func) } else { self.counted_body(code, func, &plan, i, cost) };
        self.plan = Some(plan);
        written
    }

    fn custom_name_section(&mut self, section: wasmparser::NameSectionReader<'_>) -> Result<NameSection, Error> {
        let Some(stop) = self.plan.as_ref().map(|p| p.stop) else { return reencode::utils::custom_name_section(self, section) };
        // The module's names with the stopping function's among its functions' (names that do not
        // read are left out: they are only names).
        let mut names = NameSection::new();
        let Ok(subsections) = section.into_iter().collect::<Result<Vec<_>, _>>() else {
            names.functions(&stop_names(stop));
            return Ok(names);
        };
        let mut named = false;
        for sub in subsections {
            if !named && subsection_id(&sub) > 1 {
                names.functions(&stop_names(stop));
                named = true;
            }
            match sub {
                wasmparser::Name::Function(map) => {
                    let mut functions = NameMap::new();
                    for naming in map.into_iter().map_while(Result::ok).filter(|n| n.index < stop) {
                        functions.append(naming.index, naming.name);
                    }
                    functions.append(stop, TOO_DEEP);
                    names.functions(&functions);
                    named = true;
                }
                other => {
                    // (A subsection that does not read is left out.)
                    let _ = self.parse_custom_name_subsection(&mut names, other);
                }
            }
        }
        if !named {
            names.functions(&stop_names(stop));
        }
        Ok(names)
    }
}

impl ReencodeComponent for Counter {
    fn parse_component_submodule(&mut self, component: &mut wasm_encoder::Component, parser: Parser, module: &[u8]) -> Result<(), Error> {
        let Some(plan) = Plan::make(module, self.slots).map_err(Error::UserError)? else {
            // (Nothing in it to count: as it was.)
            component.section(&RawSection { id: ComponentSectionId::CoreModule as u8, data: module });
            return Ok(());
        };
        self.plan = Some(plan);
        let mut written = Module::new();
        let done = reencode::utils::parse_core_module(self, &mut written, parser, module);
        self.plan = None;
        done?;
        component.section(&ModuleSection(&written));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Backend;
    use wasm_encoder::{ExportKind, ExportSection, IndirectNameMap};
    use wasmtime::{Instance, Store, Val};

    /// The names a test module has.
    #[derive(Clone, Copy, Debug)]
    enum Names {
        None,
        All,
        /// Its module's and its locals', not its functions'.
        NoFunctions,
    }

    const FUNCTIONS: [&str; 7] = ["depth", "pair", "out", "tail", "leaf", "wide", "vectors"];

    /// A module: `depth(n)` calls itself n times and gives n (a `return` at the bottom, its end
    /// otherwise); `pair(n)` gives `depth(n)` and n again as an i64; `out(n)` branches out of
    /// itself with `depth(n)`; `tail(n)` calls `depth` as its tail; `leaf(n)` calls nothing;
    /// `wide(n)` calls nothing but has 300 locals; `vectors(n)` calls itself n times, 64 vectors
    /// of its own live across each call (each frame as large as a compiler lays one out).
    fn module(names: Names) -> Module {
        use Instruction as I;
        let mut types = TypeSection::new();
        types.ty().function([ValType::I32], [ValType::I32]);
        types.ty().function([ValType::I32], [ValType::I32, ValType::I64]);
        let mut functions = FunctionSection::new();
        for t in [0, 1, 0, 0, 0, 0, 0] {
            functions.function(t);
        }
        let mut exports = ExportSection::new();
        for (i, name) in FUNCTIONS.iter().enumerate() {
            exports.export(name, ExportKind::Func, i as u32);
        }
        let body = |locals: Vec<(u32, ValType)>, ops: &[I]| {
            let mut f = Function::new(locals);
            for op in ops {
                f.instruction(op);
            }
            f.instruction(&I::End);
            f
        };
        let mut code = CodeSection::new();
        code.function(&body(vec![], &[
            I::LocalGet(0), I::I32Eqz, I::If(BlockType::Empty), I::I32Const(0), I::Return, I::End,
            I::LocalGet(0), I::I32Const(1), I::I32Sub, I::Call(0), I::I32Const(1), I::I32Add,
        ]));
        code.function(&body(vec![], &[I::LocalGet(0), I::Call(0), I::LocalGet(0), I::I64ExtendI32U]));
        code.function(&body(vec![], &[I::LocalGet(0), I::Call(0), I::Br(0)]));
        code.function(&body(vec![], &[I::LocalGet(0), I::ReturnCall(0)]));
        code.function(&body(vec![(1, ValType::I32)], &[I::LocalGet(0), I::I32Const(2), I::I32Mul]));
        code.function(&body(vec![(300, ValType::I32)], &[I::LocalGet(0), I::LocalSet(300), I::LocalGet(300)]));
        let mut vectors = vec![I::LocalGet(0), I::I32Eqz, I::If(BlockType::Empty), I::I32Const(0), I::Return, I::End];
        for k in 1..=64 {
            vectors.extend([I::LocalGet(0), I::I32Const(k), I::I32Add, I::I32x4Splat, I::LocalSet(k as u32)]);
        }
        vectors.extend([I::LocalGet(0), I::I32Const(1), I::I32Sub, I::Call(6)]);
        for k in 1..=64 {
            vectors.extend([I::LocalGet(k), I::I32x4ExtractLane(3), I::I32Add]);
        }
        code.function(&body(vec![(64, ValType::V128)], &vectors));
        let mut m = Module::new();
        m.section(&types).section(&functions).section(&exports).section(&code);
        if !matches!(names, Names::None) {
            let mut section = NameSection::new();
            section.module("test");
            if matches!(names, Names::All) {
                let mut functions = NameMap::new();
                for (i, name) in FUNCTIONS.iter().enumerate() {
                    functions.append(i as u32, name);
                }
                section.functions(&functions);
            }
            let (mut locals, mut n) = (IndirectNameMap::new(), NameMap::new());
            n.append(0, "n");
            locals.append(0, &n);
            section.locals(&locals);
            m.section(&section);
        }
        m
    }

    /// `module` in a component, counted against `slots`, and its module again as written.
    fn counted(module: &Module, slots: u32) -> Vec<u8> {
        let mut component = wasm_encoder::Component::new();
        component.section(&ModuleSection(module));
        let out = count_frames(&component.finish(), slots).unwrap();
        Parser::new(0)
            .parse_all(&out)
            .find_map(|p| match p.unwrap() {
                Payload::ModuleSection { unchecked_range, .. } => Some(out[unchecked_range].to_vec()),
                _ => None,
            })
            .unwrap()
    }

    /// An instance of a module on `backend`, called again and again.
    struct Run {
        store: Store<()>,
        instance: Instance,
    }

    impl Run {
        fn new(bytes: &[u8], backend: Backend) -> Run {
            let engine = wasmtime::Engine::new(&crate::config(backend).unwrap()).unwrap();
            let module = wasmtime::Module::new(&engine, bytes).unwrap();
            let mut store = Store::new(&engine, ());
            store.set_fuel(u64::MAX).unwrap();
            let instance = Instance::new(&mut store, &module, &[]).unwrap();
            Run { store, instance }
        }

        /// `name(n)`: its results, or the names of the frames it stopped in, innermost first.
        fn call(&mut self, name: &str, n: i32) -> Result<Vec<i64>, Vec<Option<String>>> {
            let f = self.instance.get_func(&mut self.store, name).unwrap();
            let mut results = vec![Val::I32(0); f.ty(&self.store).results().len()];
            match f.call(&mut self.store, &[Val::I32(n)], &mut results) {
                Ok(()) => Ok(results.iter().map(|v| v.i32().map_or_else(|| v.unwrap_i64(), i64::from)).collect()),
                Err(e) => Err(e.downcast_ref::<wasmtime::WasmBacktrace>().map_or_else(Vec::new, |b| b.frames().iter().map(|f| f.func_name().map(str::to_owned)).collect())),
            }
        }
    }

    #[test]
    fn a_frame_counts_its_parameters_locals_and_operands_and_a_small_leaf_nothing() {
        let plan = Plan::make(&module(Names::All).finish(), 1000).unwrap().unwrap();
        // depth: its parameter, two operands at the most, the frame's own.
        assert_eq!(plan.costs[0], 1 + 2 + FRAME_SLOTS);
        assert_eq!(plan.costs[4], 0, "a small leaf");
        assert_eq!(plan.costs[5], 1 + 300 + 1 + FRAME_SLOTS, "a leaf larger than {FREE_LEAF} slots");
        assert_eq!(plan.costs[6], 1 + 64 + 2 + FRAME_SLOTS);
        // (A frame larger than the whole allowance: the allowance and one.)
        assert_eq!(Plan::make(&module(Names::All).finish(), 50).unwrap().unwrap().costs[6], 51);
    }

    /// The counts on both compilers: every way out of a function takes its frame off the count, so
    /// the calls that fit fit however often they are made, and the first call past the allowance
    /// stops the module, in the stopping function, at the same depth on both.
    #[test]
    fn calls_nest_to_the_allowance_and_stop_one_past_it_on_both_compilers() {
        const SLOTS: u32 = 1000;
        for names in [Names::None, Names::All, Names::NoFunctions] {
            let original = module(names);
            let cost = Plan::make(&original.clone().finish(), SLOTS).unwrap().unwrap().costs[0] as i32;
            // depth(n) nests n + 1 frames: the deepest that fits.
            let most = SLOTS as i32 / cost - 1;
            let bytes = counted(&original, SLOTS);
            for backend in [Backend::Cranelift, Backend::Pulley] {
                let mut run = Run::new(&bytes, backend);
                for _ in 0..2_000 {
                    assert_eq!(run.call("pair", 3), Ok(vec![3, 3]), "{names:?} {backend:?}");
                    assert_eq!(run.call("out", 3), Ok(vec![3]));
                    assert_eq!(run.call("tail", 3), Ok(vec![3]));
                    assert_eq!(run.call("leaf", 21), Ok(vec![42]));
                    assert_eq!(run.call("wide", 5), Ok(vec![5]));
                }
                assert_eq!(run.call("depth", most), Ok(vec![i64::from(most)]), "{names:?} {backend:?}");
                let frames = run.call("depth", most + 1).expect_err("one frame past the allowance");
                assert_eq!(frames[0].as_deref(), Some(TOO_DEEP), "{names:?} {backend:?}: {frames:?}");
                if matches!(names, Names::All) {
                    assert_eq!(frames[1].as_deref(), Some("depth"), "the module's own names kept: {frames:?}");
                }
            }
        }
    }

    /// The whole allowance, with frames as large as a compiler lays them out (vectors live across
    /// every call): the count stops the module long before the computer's stack runs out.
    #[test]
    fn the_allowance_stops_large_frames_before_the_stack_does() {
        let bytes = counted(&module(Names::All), STACK_SLOTS);
        for backend in [Backend::Cranelift, Backend::Pulley] {
            let mut run = Run::new(&bytes, backend);
            assert!(run.call("vectors", 100).is_ok());
            let frames = run.call("vectors", 100_000).expect_err("past the allowance");
            assert_eq!(frames[0].as_deref(), Some(TOO_DEEP), "{backend:?}: stopped by the count, not the stack: {frames:?}");
        }
    }

    #[test]
    fn a_module_with_nothing_to_count_is_left_as_it_was() {
        let mut types = TypeSection::new();
        types.ty().function([ValType::I32], [ValType::I32]);
        let mut functions = FunctionSection::new();
        functions.function(0);
        let mut code = CodeSection::new();
        let mut f = Function::new([]);
        f.instruction(&Instruction::LocalGet(0));
        f.instruction(&Instruction::End);
        code.function(&f);
        let mut m = Module::new();
        m.section(&types).section(&functions).section(&code);
        assert_eq!(counted(&m, 1000), m.finish());
        assert!(count_frames(&module(Names::All).finish(), 1000).is_err(), "a module, not a component");
    }

    /// A start function would run as the module is instantiated, before anything of the battle is
    /// counted the same on every computer: refused.
    #[test]
    fn a_module_with_a_start_function_is_refused() {
        let mut types = TypeSection::new();
        types.ty().function([], []);
        let mut functions = FunctionSection::new();
        functions.function(0);
        let mut code = CodeSection::new();
        let mut f = Function::new([]);
        f.instruction(&Instruction::End);
        code.function(&f);
        let mut m = Module::new();
        m.section(&types).section(&functions).section(&wasm_encoder::StartSection { function_index: 0 }).section(&code);
        let mut component = wasm_encoder::Component::new();
        component.section(&ModuleSection(&m));
        assert_eq!(count_frames(&component.finish(), 1000).err().as_deref(), Some(NO_START));
    }
}
