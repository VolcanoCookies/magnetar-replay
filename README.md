# Magnetar replay

Read [Magnetar](https://magnetar.gniady.dev) match recordings directly from
`.msgpack.zst` files. The reader decompresses the stream, reconstructs absolute
positions and velocities, and converts older recordings to the current model.
It works on native and WebAssembly targets without running the game.

Add the library from GitHub with Cargo.

```sh
cargo add magnetar-replay --git https://github.com/VolcanoCookies/magnetar-replay
```

The default branch tracks the latest release. To pin a particular release,
append `--tag` followed by its Magnetar tag (`vMAJOR.MINOR.PATCH`).

```rust,no_run
use magnetar_replay::Replay;
use std::fs::File;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let replay = Replay::read_stream(File::open("match.msgpack.zst")?)?;
    for frame in &replay.frames {
        for ship in &frame.ships {
            println!("Tick {} — ship {} at {:?}", frame.tick, ship.id, ship.position);
        }
    }
    Ok(())
}
```

For large files, `visit_stream_frames` delivers one frame at a time and returns
the header after the stream passes its final integrity checks. The callback
can receive frames before a later read error.

On native targets, `ReplayStreamWriter` writes the current stream format and
`upgrade_stream` converts older recordings. `STREAM_VERSION` identifies the
wire format independently of the crate version.
