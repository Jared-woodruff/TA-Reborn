//! Copies of the battle made over an older copy.
//!
//! A copy of the battle is stepped ahead of it while the frame draws (the game's `game/next_tick.rs`), one a tick: made anew
//! each time it would take new memory for every unit's orders, script and way, and give it all back a tick later, which
//! took longer than the tick itself. Made over the copy of the tick before, everything goes into the memory that is there.

/// A field to be copied over. Plain data is taken as it lies there; anything else by its own [`Clone::clone_from`], which
/// keeps its memory. Which of the two a field is the compiler finds out as it looks up `take`: [`Plain`]'s takes the field
/// as it stands here, so it comes first, and there is none for data that isn't plain. (`Option`'s `clone_from` looks
/// whether there is something in either of the two: for the some fifty a unit has, that took longer than copying them.)
pub(crate) struct Field<'a, T>(pub &'a mut T);

pub(crate) trait Plain<T> {
    fn take(self, from: &T);
}

impl<T: Copy> Plain<T> for Field<'_, T> {
    #[inline(always)]
    fn take(self, from: &T) {
        *self.0 = *from;
    }
}

pub(crate) trait InPlace<T> {
    fn take(&mut self, from: &T);
}

impl<T: Clone> InPlace<T> for Field<'_, T> {
    #[inline(always)]
    fn take(&mut self, from: &T) {
        self.0.clone_from(from);
    }
}

/// A struct copied field by field, [`Clone::clone_from`] too: each field over the one that is there, its vectors keeping
/// their memory. (The derived `Clone` makes a whole new copy and lets the old one go.) The struct's own definition is what
/// names the fields: none can be forgotten. A `beside` before the fields' names the largest by far: where it is copied on
/// all cores (`on_all_cores`), it is beside all the others, at the same time.
macro_rules! copied_in_place {
    ($(#[$meta:meta])* $vis:vis struct $name:ident { beside $(#[$large_meta:meta])* $large_vis:vis $large:ident : $large_type:ty, $($(#[$field_meta:meta])* $field_vis:vis $field:ident : $type:ty),* $(,)? }) => {
        $(#[$meta])*
        $vis struct $name { $(#[$large_meta])* $large_vis $large: $large_type, $($(#[$field_meta])* $field_vis $field: $type),* }

        impl Clone for $name {
            fn clone(&self) -> $name {
                $name { $large: self.$large.clone(), $($field: self.$field.clone()),* }
            }

            fn clone_from(&mut self, from: &$name) {
                #[allow(unused_imports)]
                use crate::copied::{InPlace as _, Plain as _};
                let mut large = || self.$large.clone_from(&from.$large);
                let mut others = || {
                    $(crate::copied::Field(&mut self.$field).take(&from.$field);)*
                };
                if from.$large.on_all_cores() {
                    rayon::join(large, others);
                } else {
                    large();
                    others();
                }
            }
        }
    };
    ($(#[$meta:meta])* $vis:vis struct $name:ident { $($(#[$field_meta:meta])* $field_vis:vis $field:ident : $type:ty),* $(,)? }) => {
        $(#[$meta])*
        $vis struct $name { $($(#[$field_meta])* $field_vis $field: $type),* }

        impl Clone for $name {
            fn clone(&self) -> $name {
                $name { $($field: self.$field.clone()),* }
            }

            #[inline]
            fn clone_from(&mut self, from: &$name) {
                #[allow(unused_imports)]
                use crate::copied::{InPlace as _, Plain as _};
                $(crate::copied::Field(&mut self.$field).take(&from.$field);)*
            }
        }

        #[cfg(test)]
        impl $name {
            /// Where each field lies in memory: its name, the bytes before it and those it takes.
            #[allow(dead_code)]
            pub(crate) fn layout() -> Vec<(&'static str, usize, usize)> {
                vec![$((stringify!($field), std::mem::offset_of!($name, $field), size_of::<$type>())),*]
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
