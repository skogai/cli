use std::io::Read;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut kdl = String::new();
    std::io::stdin().read_to_string(&mut kdl)?;
    let spec: usage::Spec = kdl.parse()?;
    let commands = spec.cmd.subcommands.len();
    println!("ok: {} {commands} commands", spec.bin);
    Ok(())
}
