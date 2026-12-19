//! The [`Queries`] a module's battle asks of the game, through the contract's `queries` imports.

use crate::bindings::ta_reborn::computer_player::queries as host;
use crate::convert::{to_api, to_wit};
use ta_ai_api::{
    ADJACENCY_AFFECTS, Allowance, Answer, Blank, CategorySet, EnhancementFit, FileError, Fx, FxVec3, Line, Mark, MoveSpec, Occupant, PlacementError, Queries, Region, Seen, SelfJob, Target,
    UnitFlows, UnitId,
};

/// The game, answering a module's computer player's questions as its side may know.
pub(crate) struct HostQueries;

fn id(unit: UnitId) -> crate::wit::UnitId {
    to_wit::unit_id(unit)
}

impl Queries for HostQueries {
    fn component(&self, spec: &MoveSpec, anchor: (i32, i32)) -> Region {
        host::component(to_wit::move_spec(spec), anchor)
    }

    fn passable(&self, spec: &MoveSpec, anchor: (i32, i32), ignore: Option<u32>) -> bool {
        host::passable(to_wit::move_spec(spec), anchor, ignore)
    }

    fn region_within(&self, spec: &MoveSpec, region: Region, anchor: (i32, i32), slack: i32) -> bool {
        host::region_within(to_wit::move_spec(spec), region, anchor, slack)
    }

    fn nearest_in_component(&self, spec: &MoveSpec, region: Region, goal: (i32, i32), max_radius: i32) -> Option<(i32, i32)> {
        host::nearest_in_component(to_wit::move_spec(spec), region, goal, max_radius)
    }

    fn occupant(&self, cx: i32, cz: i32) -> Occupant {
        to_api::occupant(host::occupant(cx, cz))
    }

    fn building_at(&self, cx: i32, cz: i32) -> Option<u32> {
        host::building_at(cx, cz)
    }

    fn metal_under(&self, origin: (i32, i32), fp: (u32, u32)) -> i64 {
        host::metal_under(origin, fp)
    }

    fn ore_under(&self, origin: (i32, i32), fp: (u32, u32)) -> bool {
        host::ore_under(origin, fp)
    }

    fn height_at(&self, x: Fx, z: Fx) -> Fx {
        Fx(host::height_at(x.0, z.0))
    }

    fn depth_at(&self, x: Fx, z: Fx) -> Fx {
        Fx(host::depth_at(x.0, z.0))
    }

    fn anchor_to_pos(&self, anchor: (i32, i32), fp: (u32, u32)) -> FxVec3 {
        to_api::vec3(host::anchor_to_pos(anchor, fp))
    }

    fn way_blockers(&self, spec: &MoveSpec, from: FxVec3, to: FxVec3) -> Vec<usize> {
        to_api::ids(host::way_blockers(to_wit::move_spec(spec), to_wit::vec3(from), to_wit::vec3(to)))
    }

    fn is_enemy(&self, a: u8, b: u8) -> bool {
        host::is_enemy(a, b)
    }

    fn allied(&self, a: u8, b: u8) -> bool {
        host::allied(a, b)
    }

    fn vision_slot(&self, player: u8) -> u8 {
        host::vision_slot(player)
    }

    fn flags_at(&self, slot: u8, pos: FxVec3) -> u8 {
        host::flags_at(slot, to_wit::vec3(pos))
    }

    fn seen_by(&self, unit: UnitId, player: u8) -> Seen {
        to_api::seen(host::seen_by(id(unit), player))
    }

    fn in_sight(&self, player: u8, pos: FxVec3) -> bool {
        host::in_sight(player, to_wit::vec3(pos))
    }

    fn explored(&self, player: u8, pos: FxVec3) -> bool {
        host::explored(player, to_wit::vec3(pos))
    }

    fn enemy_centre(&self, player: u8, buildings: bool) -> Option<FxVec3> {
        host::enemy_centre(player, buildings).map(to_api::vec3)
    }

    fn is_allowed(&self, type_id: usize) -> bool {
        host::is_allowed(type_id as u32)
    }

    fn ai_ignores(&self, unit: UnitId) -> bool {
        host::ai_ignores(id(unit))
    }

    fn runs_mission_script(&self, unit: UnitId) -> bool {
        host::runs_mission_script(id(unit))
    }

    fn is_priority_target(&self, unit: UnitId) -> bool {
        host::is_priority_target(id(unit))
    }

    fn build_priority(&self, player: u8) -> Vec<usize> {
        to_api::ids(host::build_priority(player))
    }

    fn categories(&self, list: &str) -> CategorySet {
        to_api::category_set(host::categories(list))
    }

    fn can_place(&self, type_id: usize, pos: FxVec3) -> bool {
        host::can_place(type_id as u32, to_wit::vec3(pos))
    }

    fn snap_to_grid(&self, type_id: usize, pos: FxVec3) -> FxVec3 {
        to_api::vec3(host::snap_to_grid(type_id as u32, to_wit::vec3(pos)))
    }

    fn placement_error_without(&self, type_id: usize, pos: FxVec3, gone: UnitId) -> Option<PlacementError> {
        host::placement_error_without(type_id as u32, to_wit::vec3(pos), id(gone)).map(to_api::placement_error)
    }

    fn reclaim_value(&self, def: usize) -> (Fx, Fx) {
        let (metal, energy) = host::reclaim_value(def as u32);
        (Fx(metal), Fx(energy))
    }

    fn next_upgrade(&self, unit: UnitId) -> Option<usize> {
        host::next_upgrade(id(unit)).map(|t| t as usize)
    }

    fn self_work_progress(&self, unit: UnitId) -> Option<(SelfJob, Fx)> {
        host::self_work_progress(id(unit)).map(|(job, done)| (to_api::self_job(job), Fx(done)))
    }

    fn room_to_become(&self, unit: UnitId, to: usize) -> bool {
        host::room_to_become(id(unit), to as u32)
    }

    fn enhancement_fit(&self, unit: UnitId, index: u16) -> EnhancementFit {
        to_api::enhancement_fit(host::enhancement_fit(id(unit), index))
    }

    fn adjacency_bonus(&self, giver: usize, receiver: UnitId) -> ([Fx; ADJACENCY_AFFECTS], u8) {
        let (change, bits) = host::adjacency_bonus(giver as u32, id(receiver));
        (to_api::adjacency_changes(change), bits)
    }

    fn can_toggle(&self, unit: UnitId) -> bool {
        host::can_toggle(id(unit))
    }

    fn unit_flows(&self, unit: UnitId) -> UnitFlows {
        to_api::unit_flows(host::unit_flows(id(unit)))
    }

    fn stands_still(&self, unit: UnitId) -> bool {
        host::stands_still(id(unit))
    }

    fn being_taken_apart(&self, unit: UnitId) -> bool {
        host::being_taken_apart(id(unit))
    }

    fn submerged(&self, unit: UnitId) -> bool {
        host::submerged(id(unit))
    }

    fn submerged_at(&self, type_id: usize, pos: FxVec3) -> bool {
        host::submerged_at(type_id as u32, to_wit::vec3(pos))
    }

    fn in_water(&self, unit: UnitId) -> bool {
        host::in_water(id(unit))
    }

    fn in_water_at(&self, type_id: usize, pos: FxVec3) -> bool {
        host::in_water_at(type_id as u32, to_wit::vec3(pos))
    }

    fn keeps_to_own_targets(&self, type_id: usize, slot: usize, weapon: usize, target_type: usize, owner: u8) -> bool {
        host::keeps_to_own_targets(type_id as u32, slot as u32, weapon as u32, target_type as u32, owner)
    }

    fn clear_shot(&self, unit: UnitId, target: Target) -> bool {
        host::clear_shot(id(unit), to_wit::target(target))
    }

    fn allowance(&self) -> Option<Allowance> {
        Some(crate::allowance())
    }

    fn ai_files(&self) -> Vec<String> {
        crate::files::paths()
    }

    fn read_ai_file(&self, path: &str) -> Result<Vec<u8>, FileError> {
        crate::files::read(path)
    }

    fn mark(&self, mark: Mark) {
        crate::mark(mark);
    }

    fn answer(&self, answer: Answer) {
        crate::answer(answer);
    }

    fn say(&self, line: Line) {
        let blanks: Vec<(&str, Blank)> = line.blanks.iter().map(|(name, blank)| (name.as_str(), *blank)).collect();
        crate::say(line.to, &line.key, &blanks);
    }
}
