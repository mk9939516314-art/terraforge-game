#version 450

layout(push_constant) uniform ChunkPush {
    mat4 view_proj;
    vec4 sun_dir_time; // xyz = normalized sun dir, w = time_of_day
    vec4 fog_color_dist; // rgb = fog color, w = fog_end
} pc;

layout(location = 0) in vec3 in_pos;
layout(location = 1) in vec3 in_normal;
layout(location = 2) in vec2 in_uv;
layout(location = 3) in uint in_tex_layer;
layout(location = 4) in uint in_light_ao;

layout(location = 0) out vec2 v_uv;
layout(location = 1) flat out uint v_tex_layer;
layout(location = 2) out float v_shade;
layout(location = 3) out float v_fog_factor;

void main() {
    gl_Position = pc.view_proj * vec4(in_pos, 1.0);
    v_uv = in_uv;
    v_tex_layer = in_tex_layer;

    float ao = float(in_light_ao & 0xFFu) / 255.0;
    float sky = float((in_light_ao >> 8u) & 0xFFu) / 255.0;
    float blk = float((in_light_ao >> 16u) & 0xFFu) / 255.0;

    float ndotl = max(dot(in_normal, normalize(pc.sun_dir_time.xyz)), 0.0);
    float directional = 0.65 + 0.35 * ndotl;
    float ao_curve = mix(0.55, 1.0, ao);
    float light = max(max(sky, 0.38) * directional, blk);
    v_shade = clamp(light * ao_curve, 0.32, 1.15);

    float dist = gl_Position.w;
    float fog_start = pc.fog_color_dist.w * 0.45;
    v_fog_factor = clamp((dist - fog_start) / max(pc.fog_color_dist.w - fog_start, 1.0), 0.0, 1.0);
}
