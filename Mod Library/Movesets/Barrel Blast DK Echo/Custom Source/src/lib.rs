#![feature(proc_macro_hygiene)]
#![allow(non_snake_case,unused,static_mut_refs)]
mod imports; mod util; mod vars; mod dk;
#[skyline::main(name = "dk_barrel_echo")]
pub fn main() { dk::install(); }
