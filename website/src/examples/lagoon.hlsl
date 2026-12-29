// All coordinates come from Islet's material uniforms. No image assets.
float hash21(float2 p) {
    float3 p3 = frac(float3(p.xyx) * float3(.1031,.1030,.0973));
    p3 += dot(p3,p3.yzx + 33.33);
    return frac((p3.x+p3.y)*p3.z);
}
float noise(float2 p) {
    float2 i=floor(p), f=frac(p);
    float2 u=f*f*(3.-2.*f);
    return lerp(lerp(hash21(i),hash21(i+float2(1,0)),u.x),
                lerp(hash21(i+float2(0,1)),hash21(i+1.),u.x),u.y);
}
float ridge(float x,float seed) {
    float2 p=float2(x,seed);
    return noise(p)*.56+noise(2.2*p)*.27+noise(5.8*p)*.12+
           noise(16.2*p)*.04+noise(p*48.)*.01;
}
float drift(float2 p) {
    return .55*noise(p)+.28*noise(p*2.13)+.12*noise(p*5.27)+.05*noise(p*11.2);
}
float star(float2 p,float rate,float id){
    float2 uv=p*rate;
    float2 g=floor(uv);
    float t=hash21(g);
    float2 a=float2(t,hash21(g+17.))*.84+.08;
    return smoothstep(.86,1.,hash21(g+127.))*(1.-smoothstep(.005,.075,length(frac(uv)-a)))*
        (.75+.25*sin(2.*time+id+25.*t));
}
float3 atmosphere(float2 p,float2 sun,float3 top,float3 light,float3 haze) {
    float3 c=lerp(top,haze,smoothstep(-.2,.65,p.y));
    c=lerp(c,light,.88*smoothstep(.28,.62,p.y));
    float sky=1.-smoothstep(.22,.51,p.y);
    float2 cloudUV=float2(p.x*2.2+.075*time,8.*p.y-.14*p.x+.52*sin(p.x*2.));
    float mist=drift(cloudUV);
    c=lerp(c,light,smoothstep(.54,.8,mist)*(.13+.19*sky));
    c+=(star(p,30.,3.)+star(p,42.,0.)*.66)*sky*.52*step(0.,params[2].a);
    float2 diff=p-sun;
    diff.x*=size.x/size.y;
    float d=length(diff);
    c+=.43*light*exp(-5.8*d)+.16*float3(1,.86,.57)*exp(-16.*d);
    float diameter=.064;
    float disc=1.-smoothstep(diameter-.001,diameter+.001,d);
    c=lerp(c,lerp(float3(1.,1.,.93),float3(1.,.85,.61),smoothstep(-.04,.07,diff.y)),disc);
    float trail=drift(float2(p.x*5.-time*.024,p.y*130.+12.));
    return lerp(c,light,.15*smoothstep(.72,.87,trail)*smoothstep(.22,.55,p.y));
}
float3 hills(float3 c,float2 p,float3 dark,float3 haze,float seed) {
    float x=p.x;
    // Soft distant ranges give way to sharply defined, darker headlands.
    [unroll] for(int i=0;i<4;i++) {
        float z=(float)i/3.;
        float inset=abs(x-.55-.22*sin(4.*z));
        float curve=.53+z*.066-(.22-z*.11)*inset;
        float surface=curve+(.5-ridge(x*(3.7+z)+5.*z,seed+2.2*i))*(.12+.046*z);
        float b=smoothstep(surface-.001,surface+.001,p.y);
        float3 tint=lerp(haze,dark,.46+.50*z);
        tint=lerp(tint,haze,.19*smoothstep(surface,.64,p.y)*(1.-z));
        c=lerp(c,tint,b);
    }
    return c;
}
float4 shade(float2 uv) {
    float3 sky=params[0].rgb;
    float3 color=params[1].rgb;
    float3 haze=params[2].rgb;
    float3 dark=params[3].rgb;
    float2 sun=float2(params[0].a,params[1].a);
    float y=.608;
    float seed=abs(params[2].a);
    float strength=params[3].a;
    float3 c;
    if(uv.y<y){
        c=atmosphere(uv,sun,sky,color,haze);
        c=hills(c,uv,dark,haze,seed);
    }else{
        float depth=(uv.y-y)/(1.-y);
        float z=1./(depth+.12);
        float2 wave=float2(uv.x*8.*z,z*15.);
        float n=drift(wave+float2(-.5*time,.94*time));
        float m=drift(float2(wave.x*.67,wave.y*1.9)+float2(.71*time,-.4*time));
        float r=(.5*(n+m)-.5)*strength;
        float2 mirror=float2(uv.x+(.04+.07*depth)*r,2.*y-uv.y+(.023+.25*depth)*r);
        float3 reflection=lerp(color,haze,smoothstep(.02,.29,depth));
        reflection=hills(reflection,mirror,dark,haze,seed);
        c=lerp(reflection,lerp(haze,dark,.38+.57*depth),.24+smoothstep(.0,.66,depth)*.76);
        c+=r*float3(.21,.20,.22)*(.72-.36*depth);
        float dx=abs(uv.x-sun.x+(.07+.49*depth)*r);
        float shimmer=exp(-dx*(36.-18.*depth))*(1.-.82*depth);
        c=lerp(c,color,.68*shimmer+.08*(1.-depth));
        c+=float3(1.,.92,.63)*shimmer*smoothstep(.45,.67,n+.12*r)*.95;
        float specks=smoothstep(.76,.84,m)*(.38+.5*n);
        c+=specks*(.14+.5*shimmer);
        c=lerp(c,color,.4*(1.-smoothstep(0.,.0025,uv.y-y)));
    }
    // Fine animated trees are fixed to the headlands, never the water.
    [unroll]for(int side=0;side<2;side++){
        float x=side==0?uv.x:1.-uv.x;
        float coast=side==0?.705:.755;
        float reach=side==0?.255:.20;
        float edge=.0012;
        float bound=coast-.62*pow(max(0.,reach-x),1.13)-.012*ridge(17.*x,side+seed);
        float2 forest=float2(uv.x*182.,41.*side);
        float f=frac(forest.x);
        float pine=(1.-abs(2.*f-1.))*(.003+.016*hash21(floor(forest)))*(1.-smoothstep(0.,reach,x));
        float centerline=uv.y+pine;
        float shape=smoothstep(bound-edge,bound+edge,centerline)*(1.-smoothstep(coast,coast+.002,uv.y))*
             (1.-smoothstep(reach-.014,reach,x));
        c=lerp(c,dark*(.85+.05*side),shape);
    }
    c*=.88+.12*saturate(1.-1.8*dot(uv-.5,uv-.5));
    c+=(hash21(floor(uv*resolution))-.5)*.019;
    return float4(c,1.);
}
