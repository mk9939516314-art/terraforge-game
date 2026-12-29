fn main() {
    println!("TerraForge Desktop Testbed v{}", env!("CARGO_PKG_VERSION"));
}

#[cfg(test)]
mod tests {
    #[test]
    fn testbed_smoke() {
        assert_eq!(env!("CARGO_PKG_NAME"), "terraforge-desktop-testbed");
    }
}
