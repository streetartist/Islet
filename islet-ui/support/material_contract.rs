pub const HEADER: &str = r#"
cbuffer Islet : register(b0) {
    float2 resolution; float time; float scale;
    float2 pointer; float2 size;
    float4 params[4];
    float4 isletShape;
};
"#;
pub const FOOTER: &str = r#"
float4 pixel(float4 pos:SV_Position):SV_Target{
    float4 c=shade(pos.xy/resolution);
    if(isletShape.x>0.){
        float radius=min(isletShape.x,min(size.x,size.y)*.5);
        float2 q=abs(pos.xy/resolution-.5)*size-.5*size+radius;
        float d=length(max(q,0.))+min(max(q.x,q.y),0.)-radius;
        c.a*=saturate(.5-d*scale);
    }
    return float4(saturate(c.rgb)*saturate(c.a),saturate(c.a));
}
"#;
