mod specialbarrel;
// Native Spinning Kong now runs as Up-B; do not register the old Down-B port.
mod attacklw4;

pub fn install() {
    specialbarrel::install();
    attacklw4::install();
}