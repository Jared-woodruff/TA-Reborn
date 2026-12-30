//! Copies of the battle made over an older copy.
//!
//! A copy of the battle is stepped ahead of it while the frame draws (the game's `game/next_tick.rs`), one a tick: made anew
//! each time it would take new memory for every unit's orders, script and way, and give it all back a tick later, which
//! took longer than the tick itself. Made over the copy of the tick before, everything goes into the memory that is there.

/// A struct copied field by field, [`Clone::clone_from`] too: each field over the one that is there, its vectors keeping
/// their memory. (The derived `Clone` makes a whole new copy and lets the old one go.) The struct's own definition is what
/// names the fields: none can be forgotten.
macro_rules! copied_in_place {
    ($(#[$meta:meta])* $vis:vis struct $name:ident { $($(#[$field_meta:meta])* $field_vis:vis $field:ident : $type:ty),* $(,)? }) => {
        $(#[$meta])*
        $vis struct $name { $($(#[$field_meta])* $field_vis $field: $type),* }

        impl Clone for $name {
            fn clone(&self) -> $name {
                $name { $($field: self.$field.clone()),* }
            }

            fn clone_from(&mut self, from: &$name) {
                $(self.$field.clone_from(&from.$field);)*
            }
        }
    };
}

#[cfg(test)]
mod tests {
    copied_in_place! {
        /// (A struct of the kind, for the test.)
        #[derive(Debug, PartialEq)]
        pub(super) struct Thing {
            /// Its name.
            pub name: String,
            path: Vec<(i32, i32)>,
            cargo: Vec<Vec<u8>>,
            speed: i64,
        }
    }

    #[test]
    fn a_copy_over_an_older_one_keeps_its_memory() {
        let from = Thing { name: "Peewee".into(), path: vec![(1, 2), (3, 4)], cargo: vec![vec![1, 2], vec![3]], speed: 7 };
        let mut over = Thing { name: "a longer name than that".into(), path: vec![(0, 0); 100], cargo: vec![vec![9; 64]; 3], speed: 0 };
        let kept = (over.name.as_ptr(), over.path.as_ptr(), over.cargo.as_ptr(), over.cargo[0].as_ptr());
        over.clone_from(&from);
        assert_eq!(over, from);
        assert_eq!((over.name.as_ptr(), over.path.as_ptr(), over.cargo.as_ptr(), over.cargo[0].as_ptr()), kept, "no memory taken anew");
        assert_eq!(from.clone(), from);
    }
}
