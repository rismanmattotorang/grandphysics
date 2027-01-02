// The three parts of attention: `rotate` turns queries and keys by their positions and files keys and values,
// `score` gives the weight of every position, and `mix` adds the values up. Four tokens share each read of the cache.

struct Step { nb: u32, start: u32, a: u32, b: u32 }
struct Shape { heads: u32, kv_heads: u32, dim: u32, context: u32, turned: u32, scale: f32, a: u32, b: u32 }

@group(0) @binding(0) var<uniform> step: Step;
@group(0) @binding(1) var<uniform> c: Shape;
PART

