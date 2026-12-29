#version 450

layout(push_constant) uniform PushConstants {
    float aspect;
    float time;
} pc;

layout(location = 0) out vec3 v_color;

const vec2 POSITIONS[3] = vec2[](
    vec2( 0.0, -0.58),
    vec2( 0.55, 0.45),
    vec2(-0.55, 0.45)
);

const vec3 COLORS[3] = vec3[](
    vec3(0.95, 0.62, 0.18), // TerraForge amber
    vec3(0.18, 0.78, 0.52), // Verdant emerald
    vec3(0.22, 0.56, 0.92)  // Sky cerulean
);

void main() {
    vec2 pos = POSITIONS[gl_VertexIndex];
    float c = cos(pc.time * 0.5);
    float s = sin(pc.time * 0.5);
    vec2 rotated = vec2(pos.x * c - pos.y * s, pos.x * s + pos.y * c);
    rotated.x /= max(pc.aspect, 0.1);
    gl_Position = vec4(rotated, 0.0, 1.0);
    v_color = COLORS[gl_VertexIndex];
}
