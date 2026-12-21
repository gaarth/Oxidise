use std::io::{self, Read, Write};

fn main() -> io::Result<()> {
    let mut input = [0];
    io::stdin().read_exact(&mut input)?;
    let increment = if cfg!(mismatch_probe) { 2 } else { 1 };
    io::stdout().write_all(&[input[0].wrapping_add(increment)])
}
