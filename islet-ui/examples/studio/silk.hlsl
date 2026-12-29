// An analytic, rounded ribbon swept along a rippling three-dimensional ring.
// This material uses the standard Islet pixel-shader inputs only.
float2 turn(float2 p,float a){
    float sn,cs; sincos(a,sn,cs);
    return float2(cs*p.x-sn*p.y,sn*p.x+cs*p.y);
}
float3 studio(float3 v,float t){
    // Long strip lights in a midnight studio.
    float3 col=float3(0.035,0.025,0.106);
    float band=v.y+0.33*v.x+0.12*sin(5.*v.x+t);
    float a=abs(band-0.27);
    float b=abs(band+0.59);
    float k=abs(v.x+v.y*.19+.7);
    col+=float3(0.36,0.66,1.34)*exp(-a*5.5);
    col+=float3(1.04,1.06,1.22)*exp(-a*a*400.);
    col+=float3(1.05,0.29,0.48)*exp(-b*6.);
    col+=float3(1.05,0.83,0.48)*exp(-b*b*2200.);
    col+=float3(0.69,0.33,1.11)*exp(-k*5.);
    col+=float3(0.75,0.78,1.02)*exp(-k*k*2110.);
    col+=float3(0.32,0.17,0.54)*smoothstep(0.69,1.,v.z);
    return col;
}
float outline(float3 p,float2 spin,float2 ripple,float width){
    float len=max(0.001,length(p.xy));
    float2 u=p.xy/len;
    float2 h=float2(u.x*u.x-u.y*u.y,2.*u.x*u.y);
    float2 q=float2(len-1.08-0.105*dot(h,spin),p.z-0.32*dot(h,ripple));
    float2 n=float2(h.x*spin.x-h.y*spin.y,h.y*spin.x+h.x*spin.y);
    q=float2(dot(q,n),dot(q,float2(-n.y,n.x)));
    float rounded=0.055;
    float2 edge=abs(q)-float2(width,0.076);
    return min(max(edge.x,edge.y),0.)+length(max(edge,0.))-rounded;
}
float noise21(float2 p){return frac(52.982*frac(dot(p,float2(0.06711056,0.00583715))));}
float4 shade(float2 uv){
    float2 screen=(uv-0.5)*float2(resolution.x/resolution.y,1.);
    float t=time;
    float life=params[0].x, zoom=params[0].y, yaw=params[0].z;
    float shift=params[0].w;
    float2 mouse=pointer.x<0.?float2(0.,0.):(pointer/size-0.5)*.22;
    float2 xy=(screen-float2(shift,0.)-mouse)*3.1/zoom;
    float2 spin=float2(cos(.84*t),sin(.84*t));
    float2 ripple=float2(cos(.54*t+.7),sin(.54*t+.7));
    float width=.24+.11*sin(t*1.24);
    float3 ro=float3(0.,0.,3.65);
    float3 rd=normalize(float3(xy,-3.65));
    float roll=t*0.44-0.55;
    ro.xz=turn(ro.xz,yaw);
    rd.xz=turn(rd.xz,yaw);
    ro.yz=turn(ro.yz,.35+.21*sin(.94*t));
    rd.yz=turn(rd.yz,.35+.21*sin(.94*t));
    ro.xy=turn(ro.xy,roll);
    rd.xy=turn(rd.xy,roll);

    float3 background=float3(.018,.023,.049);
    float3 blue=float3(.08,.16,.53);
    float3 coral=float3(.61,.10,.28);
    background+=blue*exp(-3.8*length(screen-float2(-.44,.28)));
    background+=coral*exp(-5.3*length(screen-float2(.49,-.15)));
    float dist=1.76,nearest=10.,d=10.;
    float3 pos=ro;
    [loop]for(int i=0;i<64;i++){
        pos=ro+dist*rd;
        d=outline(pos,spin,ripple,width);
        nearest=min(nearest,d);
        if(d<.0017||dist>5.58) break;
        dist+=d*.59;
    }
    float3 flare=lerp(float3(.27,.21,.81),float3(.89,.28,.46),uv.x);
    float halo=.21*exp(-max(0.,nearest)*8.)+.095*exp(-max(0.,nearest)*34.);
    float3 pixelColor=background+halo*flare;
    if(d<.005){
        float2 e=float2(.0015,0.);
        float3 normal=normalize(float3(
            outline(pos+e.xyy,spin,ripple,width)-outline(pos-e.xyy,spin,ripple,width),
            outline(pos+e.yxy,spin,ripple,width)-outline(pos-e.yxy,spin,ripple,width),
            outline(pos+e.yyx,spin,ripple,width)-outline(pos-e.yyx,spin,ripple,width)
        ));
        float fres=pow(saturate(1.-abs(dot(rd,normal))),2.3);
        float3 reflection=reflect(rd,normal);
        float3 transmission=refract(rd,normal,.72);
        float phase=dot(normal,rd)*4.+pos.y*2.5+pos.x*1.4+t;
        float3 iridescence=.5+.5*cos(phase+float3(.2,2.1,4.3));
        float3 material=studio(reflection,t)*(.58+fres*.63)
            +studio(transmission.zxy,t)*(.14+.25*iridescence)
            +iridescence*(.13+.36*fres);
        float edge=pow(1.-saturate(abs(dot(normal,rd))),9.);
        material+=float3(.92,.95,1.)*edge;
        material*=.84+.15*cos(phase*1.4);
        material+=.011*cos(112.*phase+pos.x*90.);
        pixelColor=lerp(pixelColor,material,1.-smoothstep(.0017,.005,d));
    }
    float vignette=1.-smoothstep(.24,.64,abs(screen.y));
    pixelColor*=vignette;
    pixelColor=lerp(float3(.025,.029,.058),pixelColor,life);
    pixelColor+=.024*(noise21(uv*resolution)-.5);
    return float4(pixelColor,1.);
}
