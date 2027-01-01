#version 330 core
in vec2 uv;
out vec4 color;
uniform sampler2D source;
uniform int mode;
uniform vec4 params; // pass-dependent strength, radius, pixel step and threshold
uniform vec4 bounds; // used texture fraction, half texel
uniform vec3 tint;
uniform vec4 gaps;   // title and window controls, local x

vec3 sampleAt(vec2 offset) {
    vec2 coord = clamp(uv * bounds.xy + offset, bounds.zw, bounds.xy - bounds.zw);
    vec3 v = texture(source, coord).rgb;
    if (mode == 1) {
        float peak = max(max(v.r,v.g),v.b);
        v *= smoothstep(0.37,0.84,peak);
    }
    return v;
}

float roundedBox(vec2 halfSize, float radius) {
    vec2 d = abs((uv * 2.0 - 1.0) * halfSize) - halfSize + radius;
    return min(max(d.x,d.y),0.0) + length(max(d,0.0)) - radius;
}

void main() {
    if (mode == 0) {
        float d = roundedBox(params.xy * 0.5, params.z);
        float x = uv.x * params.x;
        if (uv.y > 0.5 && (x >= gaps.x && x <= gaps.y || x >= gaps.z && x <= gaps.w)
            && (1.0 - uv.y) * params.y < params.z) discard;
        float aa = max(fwidth(d),0.35);
        float rim = 1.0 - smoothstep(0.0, aa * 1.25, abs(d + 0.85));
        float halo = exp(-0.14*d*d);
        color = vec4(tint * (rim * 0.14 + halo * 0.07) * params.w, 0.0);
    } else if (mode <= 3) {
        // Paired bilinear taps of a normalized nine-tap Gaussian, one axis per pass.
        vec2 stepUV = params.xy;
        vec3 blurred = sampleAt(vec2(0.0)) * 0.227027;
        blurred += (sampleAt(stepUV * 1.384615) + sampleAt(-stepUV * 1.384615)) * 0.316216;
        blurred += (sampleAt(stepUV * 3.230769) + sampleAt(-stepUV * 3.230769)) * 0.070270;
        color = vec4(blurred,1.0);
    } else if (mode == 4) {
        // Premultiplied blending with zero alpha adds light without covering the original.
        color = vec4(sampleAt(vec2(0.0)) * params.w,0.0);
    } else {
        float d = roundedBox(params.xy * 0.5, params.z);
        float a = (1.0 - smoothstep(-1.0,0.0,d)) * params.w;
        color = vec4(sampleAt(vec2(0.0))*a,a);
    }
}
