//! A player's state, in the three parts its bytes come in: [`head`] (to the end of the
//! inventory's header), [`items`] (the kit's items, a gun's state among them) and [`rest`] (the
//! damage model, the controller and what the patches save after them). Each part is a group of
//! columns by [`Place`](crate::id::Place). [`portable`] is what a gun in the hands and a
//! carried battery both end with.

pub mod head;
pub mod items;
pub mod portable;
pub mod rest;
