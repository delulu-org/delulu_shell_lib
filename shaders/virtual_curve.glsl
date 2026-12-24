//!HOOK OUTPUT
//!BIND HOOKED
//!DESC IMAX Curved Ultrawide Display

// The strength of the curve (our slider value)
#define CURVE_STRENGTH 0.08 
// Vertical zoom to prevent the "squished" (chepta) look
#define VERTICAL_ZOOM 1.08 

vec4 hook() {
    // Current coordinate (0.0 to 1.0)
    vec2 pos = HOOKED_pos;

    // Normalize X from -1.0 to 1.0
    float nx = pos.x * 2.0 - 1.0;
    
    // 1. Calculate the curved screen bounds
    float compression = CURVE_STRENGTH * (1.0 - (nx * nx));
    float top_bound = compression / 2.0;
    float bottom_bound = 1.0 - compression / 2.0;

    // 2. Anti-aliasing for the smooth curved screen edge (keeps curve as is)
    float edge = HOOKED_pt.y * 1.5; 
    float alpha_bottom = smoothstep(top_bound - edge, top_bound + edge, pos.y);
    float alpha_top = 1.0 - smoothstep(bottom_bound - edge, bottom_bound + edge, pos.y);
    float alpha = alpha_bottom * alpha_top;

    // 3. Sample and warp the video
    vec2 distorted_pos = pos;
    // Map the coordinate to fit the curved bounds
    distorted_pos.y = (pos.y - top_bound) / (1.0 - compression);
    // Apply vertical zoom from the center to fix the aspect ratio
    distorted_pos.y = (distorted_pos.y - 0.5) / VERTICAL_ZOOM + 0.5;

    // If the video itself goes out of bounds, render black
    if (distorted_pos.y < 0.0 || distorted_pos.y > 1.0) {
        return vec4(0.0, 0.0, 0.0, 1.0);
    }

    vec4 color = HOOKED_tex(distorted_pos);
    
    // Blend the curved screen mask
    return mix(vec4(0.0, 0.0, 0.0, 1.0), color, alpha);
}
