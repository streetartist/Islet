float4 shade(float2 uv) {
    float2 v = uv * size - pointer;
    float glow = exp(-dot(v, v) / 3400.0) * step(0.0, pointer.x);
    float3 ink = params[0].rgb * (0.78 + 0.22 * uv.x);
    ink += float3(0.16, 0.26, 0.35) * glow;
    return float4(ink, 1.0);
}
