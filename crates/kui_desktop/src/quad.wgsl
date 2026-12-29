struct View { size: vec2f, scale: f32, unused: f32 }
@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var atlas: texture_2d<f32>;

struct In {
    @location(0) rect: vec4f,
    @location(1) params: vec4f,
    @location(2) color: vec4f,
    @location(3) uv: vec4f,
    @location(4) clip: vec4f,
}
struct Out {
    @builtin(position) at: vec4f,
    @location(0) from_center: vec2f,
    @location(1) uv: vec2f,
    @location(2) @interpolate(flat) half_size: vec2f,
    @location(3) @interpolate(flat) color: vec4f,
    @location(4) @interpolate(flat) params: vec4f,
    @location(5) @interpolate(flat) clip: vec4f,
    @location(6) place: vec2f,
}

@vertex
fn vertex(@builtin(vertex_index) index: u32, in: In) -> Out {
    let corner = vec2f(f32(index & 1u), f32(index >> 1u));
    let half_size = in.rect.zw * 0.5;
    let margin = select(in.params.y * 1.5 + 1.0, 0.0, in.params.z > 0.5);
    var out: Out;
    let center = in.rect.xy + half_size;
    let at = clamp(center + (corner * 2.0 - 1.0) * (half_size + margin), in.clip.xy, in.clip.zw);
    out.from_center = at - center;
    out.at = vec4f(at / view.size * vec2f(2.0, -2.0) + vec2f(-1.0, 1.0), 0.0, 1.0);
    out.uv = in.uv.xy + (at - in.rect.xy) / max(in.rect.zw, vec2f(1e-6)) * in.uv.zw;
    out.half_size = half_size;
    out.color = in.color;
    out.params = in.params;
    out.clip = in.clip;
    out.place = at;
    return out;
}

fn to_edge(from_center: vec2f, half_size: vec2f, radius: f32) -> f32 {
    let corner = abs(from_center) - half_size + radius;
    return length(max(corner, vec2f(0.0))) + min(max(corner.x, corner.y), 0.0) - radius;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4f {
    let texel = vec2i(in.uv * vec2f(textureDimensions(atlas)));
    let softness = in.params.y;
    let distance = to_edge(in.from_center, in.half_size, in.params.x);
    var coverage: f32;
    if in.params.z > 0.5 {
        coverage = textureLoad(atlas, texel, 0).r;
    } else if softness > 0.0 {
        coverage = 1.0 - smoothstep(-softness, softness * 1.5, distance);
    } else {
        coverage = clamp(0.5 - distance * view.scale, 0.0, 1.0);
    }
    if in.params.w > 0.0 {
        let outside = to_edge(in.place - (in.clip.xy + in.clip.zw) * 0.5, (in.clip.zw - in.clip.xy) * 0.5, in.params.w);
        coverage *= clamp(0.5 - outside * view.scale, 0.0, 1.0);
    }
    return vec4f(in.color.rgb, 1.0) * in.color.a * coverage;
}
