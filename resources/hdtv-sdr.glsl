//!HOOK OUTPUT
//!BIND HOOKED
//!DESC HDTV SDR transfer to sRGB
vec4 hook() {
    vec4 c = HOOKED_tex(HOOKED_pos);
    vec3 linear_rgb = pow(max(c.rgb, vec3(0.0)), vec3(1.9609375));
    vec3 low = 12.92 * linear_rgb;
    vec3 high = 1.055 * pow(linear_rgb, vec3(1.0 / 2.4)) - 0.055;
    c.rgb = mix(high, low, lessThanEqual(linear_rgb, vec3(0.0031308)));
    return c;
}
