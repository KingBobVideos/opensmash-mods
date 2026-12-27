mod agent;
mod acmd;
mod status;
mod frame;


pub fn install() {
    acmd::install();
    status::install();
    agent::install();
    frame::install();
}