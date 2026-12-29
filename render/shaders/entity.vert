#version 450

layout(push_constant) uniform EntityPush {
    mat4 view_proj;
    vec4 sun_dir;
} pc;

layout(location = 0) in vec3 in_pos;
layout(location = 1) in vec3 in_normal;
layout(location = 2) in vec4 in_color;

layout(location = 0) out vec4 v_color;

void main() {
    gl_Position = pc.view_proj * vec4(in_pos, 1.0);
    float ndotl = max(dot(normalize(in_normal), normalize(pc.sun_dir.xyz)), 0.0);
    float shade = 0.52 + 0.48 * ndotl;
    v_color = vec4(in_color.rgb * shade, in_color.a);
}
