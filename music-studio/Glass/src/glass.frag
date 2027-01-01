#version 330 core
in vec2 uv;
uniform vec3 tint;
uniform vec4 params;
out vec4 color;
float haze(vec2 p, vec2 center, vec2 scale) {
    vec2 d = (p-center)*scale;
    return exp(-dot(d,d));
}
void main(){
    float t = params.x*0.20;
    vec2 p = uv;
    float aspect = clamp(params.w,0.6,2.0);
    vec2 drift = vec2(0.10*sin(t),0.065*cos(t*1.34));
    float top = haze(p,vec2(0.15,1.03)+drift,vec2(2.1*aspect,3.7));
    float low = haze(p,vec2(0.92,0.18)-drift,vec2(2.8*aspect,3.2));
    float ridge = p.y - 0.75 - 0.13*sin(p.x*3.7+t) - 0.16*p.x;
    float veil = exp(-75.0*ridge*ridge)*(1.0-p.x);
    float strength = (0.045*top + 0.035*low + 0.015*veil)*(1.0+0.28*params.y)*params.z;
    vec3 light = mix(tint,vec3(1.),0.18*top);
    color=vec4(light*strength,strength);
}
