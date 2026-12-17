# Shardweb
experiments in foss gaming

## nOvum

`novum/` holds nOvum, the game, built on the [Susuki](https://github.com/Baylel-Games/susuki) engine (Rust + wgpu, MIT, by Baylel Games; snapshot of upstream commit c791459 without `examples/viraj`). The engine is extended with dynamic lighting, a cutaway, a heightfield terrain pass and sun shadows. The game code lives in `novum/examples/novum` (walkthrough, cave, shard, timelapse and lightlab scenes) with the shard generator in `novum/examples/genesis`.

Try it without opening a window:

```
cd novum
cargo run --release --example genesis -- --export 7 200
cargo run --release --example growexport
cargo run --release --example novum -- --bench --scene shard --shot shard.png
```
