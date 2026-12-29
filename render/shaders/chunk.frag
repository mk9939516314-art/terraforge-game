#version 450

layout(set = 0, binding = 0) uniform sampler2DArray u_tex_array;

layout(push_constant) uniform ChunkPush {
    mat4 view_proj;
    vec4 sun_dir_time;
    vec4 fog_color_dist;
} pc;

layout(location = 0) in vec2 v_uv;
layout(location = 1) flat in uint v_tex_layer;
layout(location = 2) in float v_shade;
layout(location = 3) in float v_fog_factor;

layout(location = 0) out vec4 out_color;

void main() {
    vec4 texel = texture(u_tex_array, vec3(v_uv, float(v_tex_layer)));
    if (texel.a < 0.1) {
        discard;
    }
    vec3 lit = texel.rgb * v_shade;
    vec3 final_rgb = mix(lit, pc.fog_color_dist.rgb, v_fog_factor);
    out_color = vec4(final_rgb, texel.a);
}
