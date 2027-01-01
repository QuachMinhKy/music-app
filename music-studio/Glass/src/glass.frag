#version 330 core
in vec2 uv;
uniform vec3 tint;
uniform vec4 params;
uniform vec4 bounds; // xy = rect center in NDC (-1..1), zw = half-size in NDC
out vec4 color;

float haze(vec2 p, vec2 center, vec2 scale) {
    vec2 d = (p - center) * scale;
    return exp(-dot(d, d));
}

// Interleaved gradient noise for zero-cost anti-banding dithering on dark gradients
float ign(vec2 fragCoord) {
    vec3 magic = vec3(0.06711056, 0.00583715, 52.9829189);
    return fract(magic.z * fract(dot(fragCoord, magic.xy)));
}

void main() {
    float t = params.x * 0.22;
    float pulse = params.y;
    float light_mul = params.z;
    float aspect = clamp(params.w, 0.5, 2.2);

    // Map fullscreen triangle uv into local stage UV (0..1)
    vec2 ndc = uv * 2.0 - 1.0;
    vec2 half_sz = max(bounds.zw, vec2(0.001));
    vec2 local = (ndc - bounds.xy) / half_sz; // -1..1 inside grid_rect
    vec2 p = local * 0.5 + 0.5;

    // Rounded-box SDF mask so aurora shader never bleeds outside frameless rounded corners
    vec2 px_scale = vec2(aspect, 1.0);
    vec2 q = (abs(local) - vec2(1.0 - 0.055 / px_scale.x, 1.0 - 0.055)) * px_scale;
    float sdf = length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - 0.055;
    float mask = 1.0 - smoothstep(-0.008, 0.004, sdf);
    if (mask <= 0.001) {
        color = vec4(0.0);
        return;
    }

    vec2 drift = vec2(0.11 * sin(t), 0.07 * cos(t * 1.31));
    float top = haze(p, vec2(0.16, 0.94) + drift, vec2(1.95 * aspect, 3.2));
    float low = haze(p, vec2(0.88, 0.16) - drift, vec2(2.45 * aspect, 2.9));
    float mid = haze(p, vec2(0.50, 0.52) + drift * 0.6, vec2(2.2 * aspect, 2.6));

    // Multi-layer silk aurora ribbons
    float wave1 = p.y - 0.72 - 0.12 * sin(p.x * 3.6 + t * 1.15) - 0.14 * p.x;
    float wave2 = p.y - 0.34 + 0.10 * cos(p.x * 4.4 - t * 0.92) + 0.08 * p.x;
    float silk1 = exp(-68.0 * wave1 * wave1) * (1.0 - 0.65 * p.x);
    float silk2 = exp(-85.0 * wave2 * wave2) * (0.35 + 0.65 * p.x);

    float strength = (0.050 * top + 0.038 * low + 0.018 * mid + 0.020 * silk1 + 0.014 * silk2)
                   * (1.0 + 0.32 * pulse) * light_mul;

    // Subtle dithering eliminates dark banding completely
    float dither = (ign(gl_FragCoord.xy) - 0.5) * (1.2 / 255.0);
    strength = max(0.0, strength + dither) * mask;

    vec3 hi = mix(tint, vec3(1.0), 0.22 * top + 0.14 * silk1);
    color = vec4(hi * strength, strength);
}
