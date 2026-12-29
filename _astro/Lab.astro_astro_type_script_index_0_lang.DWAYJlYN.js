const N=`// All coordinates come from Islet's material uniforms. No image assets.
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
`,O="attribute vec2 p; void main() { gl_Position = vec4(p,0.,1.); }",Y=`precision highp float;
uniform vec2 size, resolution;
uniform float time;
uniform vec4 params[4];
float saturate(float a) { return clamp(a,0.,1.); }
${N.replaceAll("float2","vec2").replaceAll("float3","vec3").replaceAll("float4","vec4").replaceAll("[unroll]","").replaceAll("lerp(","mix(").replaceAll("frac(","fract(").replaceAll("(float)i","float(i)").replaceAll("2.2*i","2.2*float(i)").replaceAll("side+seed","float(side)+seed").replaceAll("*side","*float(side)")}
void main() {
  vec2 uv = gl_FragCoord.xy / resolution;
  gl_FragColor = shade(vec2(uv.x, 1. - uv.y));
}`;function H(e){const t=e.getContext("webgl",{alpha:!1,antialias:!1,depth:!1,powerPreference:"low-power"});if(!t)return null;const o=t.createProgram();if(!o)return null;for(const[r,h]of[[t.VERTEX_SHADER,O],[t.FRAGMENT_SHADER,Y]]){const i=t.createShader(r);if(!i)return null;if(t.shaderSource(i,h),t.compileShader(i),!t.getShaderParameter(i,t.COMPILE_STATUS))return console.warn(t.getShaderInfoLog(i)),null;t.attachShader(o,i),t.deleteShader(i)}if(t.linkProgram(o),!t.getProgramParameter(o,t.LINK_STATUS))return null;t.useProgram(o);const l=t.createBuffer();t.bindBuffer(t.ARRAY_BUFFER,l),t.bufferData(t.ARRAY_BUFFER,new Float32Array([-1,-1,3,-1,-1,3]),t.STATIC_DRAW);const n=t.getAttribLocation(o,"p");t.enableVertexAttribArray(n),t.vertexAttribPointer(n,2,t.FLOAT,!1,0,0);const c=t.getUniformLocation(o,"resolution"),d=t.getUniformLocation(o,"size"),p=t.getUniformLocation(o,"time"),f=t.getUniformLocation(o,"params[0]");return(r,h)=>{const i=e.width,m=e.height;t.viewport(0,0,i,m),t.uniform2f(c,i,m),t.uniform2f(d,i,m),t.uniform1f(p,r),t.uniform4fv(f,h),t.drawArrays(t.TRIANGLES,0,3)}}function G(e){const t=e.getContext("2d");return(o,l)=>{const n=e.width,c=e.height,d=s=>`rgb(${l[s]*255},${l[s+1]*255},${l[s+2]*255})`,p=n*l[3],f=c*l[7],r=c*.61,h=t.createLinearGradient(0,0,0,r);h.addColorStop(0,d(0)),h.addColorStop(.7,d(8)),h.addColorStop(1,d(4)),t.fillStyle=h,t.fillRect(0,0,n,c);const i=t.createRadialGradient(p,f,0,p,f,c*.39);i.addColorStop(0,"#ffffdd"),i.addColorStop(.25,"#ffe6a59a"),i.addColorStop(1,"#ffd59a00"),t.fillStyle=i,t.fillRect(0,0,n,c),t.fillStyle="#fff9de",t.beginPath(),t.arc(p,f,c*.064,0,2*Math.PI),t.fill();for(let s=0;s<4;s++){t.beginPath(),t.moveTo(0,r);for(let g=0;g<=n+2;g+=2){const u=g/n,w=.44+s*.05-.16*Math.abs(u-.5)+.035*Math.sin(u*11+2*s)+.019*Math.cos(29*u+s)+.005*Math.sin(110*u+5*s)+.002*Math.sin(230*u+2*s);t.lineTo(g,c*w)}t.lineTo(n,r),t.closePath(),t.globalAlpha=.32+s*.19,t.fillStyle=d(12),t.fill()}t.globalAlpha=1;const m=t.createLinearGradient(0,r,0,c);m.addColorStop(0,d(8)),m.addColorStop(1,d(12)),t.fillStyle=m,t.fillRect(0,r,n,c-r);for(let s=0;s<175;s++){const g=s/175,u=(g+.002*Math.sin(61*s+o*2))*(c-r),w=(Math.sin(s*72+o)+Math.sin(s*18+o*1.8))*(.01+g*.055)*n;t.fillStyle=s%2?"#ffffcb":d(4),t.globalAlpha=(.35+.24*Math.sin(s*33+o*3))*(1-g);const b=n*(.005+Math.pow(Math.sin(17*s),4)*.085)*(1+g);t.fillRect(p+w-b*.5,r+u,b,Math.max(1,c*.004))}t.globalAlpha=1}}const y=e=>document.querySelector(e),V=document.documentElement.dataset.lang,$=V==="zh",R=(e,t)=>$?e:t,P=matchMedia("(prefers-reduced-motion: reduce)"),L=y(".lab"),A=Array.from(document.querySelectorAll(".lab [role=tab]"));let k=0;const X=[K,j,J],I=new Map;let x;function T(e,t=!1){k=e,t&&location.hash!=="#"+A[e].id&&history.replaceState(history.state,"","#"+A[e].id),A.forEach((o,l)=>{o.tabIndex=l===e?0:-1,o.setAttribute("aria-selected",String(l===e)),document.getElementById(o.getAttribute("aria-controls")).hidden=l!==e}),x&&(I.has(e)||I.set(e,X[e]()),I.get(e)())}A.forEach((e,t)=>{e.onclick=()=>T(t,!0),e.onkeydown=o=>{const l={ArrowRight:t+1,ArrowLeft:t-1,Home:0,End:A.length-1};if(!(o.key in l))return;o.preventDefault();const n=(l[o.key]+A.length)%A.length;T(n,!0),A[n].focus()}});function D(){const e=A.findIndex(t=>"#"+t.id===location.hash);e!==-1&&T(e)}D();window.addEventListener("hashchange",D);function U(e,t){let o=0,l=0;e.onpointerdown=n=>{n.button!==0||!n.isPrimary||(e.setPointerCapture(n.pointerId),o=n.clientX,l=n.clientY)},e.onpointermove=n=>{e.hasPointerCapture(n.pointerId)&&(t(n.clientX-o,n.clientY-l),o=n.clientX,l=n.clientY)},e.onkeydown=n=>{const c={ArrowLeft:[-1,0],ArrowRight:[1,0],ArrowUp:[0,-1],ArrowDown:[0,1]};if(!(n.key in c))return;const[d,p]=c[n.key];n.preventDefault(),t(d*(n.shiftKey?28:8),p*(n.shiftKey?28:8))}}const M=(e,t,o)=>Math.max(t,Math.min(e,o));function K(){const e=y(".lagoon");let t=y(".lagoon canvas"),o=H(t);if(o)e.dataset.renderer="webgl";else{const a=t.cloneNode();t.replaceWith(a),t=a,o=G(t),e.dataset.renderer="canvas"}const l=y("#pause-motion"),n=Array.from(document.querySelectorAll("[data-palette]"));let c=!1,d=!P.matches,p=0,f=0,r=0,h=.68,i=.36,m=2,s=2,g=-1e3;function u(){!p&&c&&k===0&&!document.hidden&&(p=requestAnimationFrame(w))}function w(a){if(p=0,!c||k!==0||document.hidden)return;const v=a-f,S=P.matches?1:M((a-g)/520,0,1);if(v<30&&d&&S===1){u();return}d&&(r+=M(v,0,90)*.001),f=a;const _=x.uniforms(s,m,S);o(r,new Float32Array(x.memory.buffer,_,16)),(d||S<1)&&u()}function b(a,v){h=M(a,.08,.92),i=M(v,.13,.51),x.move_sun(h,i),u()}function E(){if(k!==0||!t.clientWidth)return;const a=Math.min(devicePixelRatio||1,1.6);t.width=Math.round(t.clientWidth*a),t.height=Math.round(t.clientHeight*a),u()}U(t,(a,v)=>b(h+a/t.clientWidth,i+v/t.clientHeight)),t.addEventListener("pointerdown",a=>{a.button===0&&a.isPrimary&&b(a.offsetX/t.clientWidth,a.offsetY/t.clientHeight)}),t.addEventListener("webglcontextlost",a=>a.preventDefault()),t.addEventListener("webglcontextrestored",()=>{const a=H(t);a&&(o=a,u())});function z(){const a=d?R("暂停动画","Pause animation"):R("播放动画","Play animation");l.setAttribute("aria-label",a),l.title=a,l.querySelector("path").setAttribute("d",d?"M8 4v16m8-16v16":"M6 3.5 20 12 6 20.5z"),u()}return z(),l.onclick=()=>{d=!d,z()},P.addEventListener("change",()=>{d=!P.matches,z()}),n.forEach(a=>a.onclick=()=>{const v=Number(a.dataset.palette);v!==m&&(n.forEach(S=>S.setAttribute("aria-pressed",String(S===a))),s=m,m=v,g=performance.now(),y(".landscape-heading strong").textContent=a.title,u())}),y("[data-sun-reset]").onclick=()=>{b(.68,.36),n[0].click()},new ResizeObserver(E).observe(e),new IntersectionObserver(([a])=>{c=a.isIntersecting,u()}).observe(e),document.addEventListener("visibilitychange",u),E}function j(){const e=y(".page-paper"),t=y(".page-paper canvas"),o=t.getContext("2d"),l=y(".figure"),n=y("[data-article]").textContent,c=$?n.match(/.[。？，、！；：”]*/gu):n.match(/\S+\s*/g),d=y("[data-flow-next]");let p=0,f=1,r=0,h=0,i=0,m=0,s=.54,g=.47,u=16,w=28;function b(){if(k!==1||r<=0||h<=0)return;const a=(r-i)*s,v=(h-m)*g;l.style.transform=`translate3d(${a}px,${v}px,0)`;const S=x.reflow(r,h,a+i*.094,v+m*.012,i*.86,m*.977);f=x.page_count(),p=M(p,0,Math.max(f-1,0));const _=x.start_of(p),B=x.start_of(p+1);d.hidden=f<2;const q=p+1<f?R("下页","Next"):R("首页","First");d.textContent=`${p+1} / ${f} · ${q}`;const F=new Float32Array(x.memory.buffer,x.coordinates(),2*S);o.clearRect(0,0,r,h),o.fillStyle=getComputedStyle(document.body).getPropertyValue("--body").trim();for(let C=_;C<B;C++)o.fillText(c[C],F[C*2],F[C*2+1]+w*.51)}function E(){if(k!==1||!e.clientWidth)return;r=e.clientWidth,h=e.clientHeight;const a=Math.min(3,devicePixelRatio||1);i=Math.min(r*(r<410?.52:.45),h*1.1,265),m=i*2/3,l.style.width=i+"px",t.width=Math.round(r*a),t.height=Math.round(h*a),o.setTransform(a,0,0,a,0,0),u=r<380?15:16,w=r<380?24:27,o.font=`${u}px ${getComputedStyle(document.body).fontFamily}`,o.textBaseline="middle",x.start_article();for(const v of c)x.add_word(o.measureText(v).width+($?.55:0));x.prepare_article(w),b()}U(l,(a,v)=>{s=M(s+a/(r-i),0,1),g=M(g+v/(h-m),0,1),b()}),d.onclick=()=>{p=(p+1)%f,b()};const z=()=>{s=.54,g=.47,p=0,b()};return l.ondblclick=z,l.onclick=a=>{a.detail===0&&z()},y("[data-flow-reset]").onclick=z,new ResizeObserver(E).observe(e),document.fonts.ready.then(E),document.addEventListener("islet:theme",b),E}function J(){const e=y(".viewport"),t=y(".plane"),o=new Map;function l(){if(k!==2||!e.clientHeight)return;const n=e.scrollTop,c=e.clientHeight,d=x.first_row(n,c),p=x.end_row(n,c);for(const[f,r]of o)(f<d||f>=p)&&(r.remove(),o.delete(f));for(let f=d;f<p;f++){if(o.has(f))continue;const r=document.createElement("div");r.setAttribute("role","listitem"),r.setAttribute("aria-setsize","100000"),r.setAttribute("aria-posinset",String(f+1)),r.style.transform=`translateY(${f*50}px)`;const h=document.createElement("span"),i=f*137.50776405%360;for(const[s,g]of[[0,22],[102,72],[49,59],[-28,18]]){const u=document.createElement("i");u.style.background=`hsl(${i+s} 68% ${g}%)`,h.append(u)}const m=document.createElement("samp");m.textContent=`${Math.round(i)}°`,r.append(h,R("色板 ","Palette ")+String(f+1).padStart(6,"0"),m),t.insertBefore(r,o.get(f+1)??null),o.set(f,r)}y("[data-span]").textContent=`${d+1} – ${p} / 100,000`,y("[data-total]").textContent=$?`已构建 ${o.size} 行`:`${o.size} rows built`}return e.addEventListener("scroll",l,{passive:!0}),new ResizeObserver(l).observe(e),document.querySelectorAll("[data-jump]").forEach(n=>n.onclick=()=>{const c=n.dataset.jump;e.scrollTop=c==="first"?0:c==="last"?e.scrollHeight:(e.scrollHeight-e.clientHeight)/2,l()}),l}async function Q(){try{const e=await fetch(L.dataset.module);if(!e.ok)throw Error("Missing module");x=(await WebAssembly.instantiate(await e.arrayBuffer(),{})).instance.exports,T(k),L.dataset.ready="true"}catch(e){console.warn("Demo unavailable",e),L.dataset.ready="false",y(".lab-note span").textContent=R("交互示例暂时无法加载，仍可查阅 Rust 代码和原生示例。","Demo unavailable. Rust snippets and native examples are still available.")}}const W=new IntersectionObserver(e=>{e.some(t=>t.isIntersecting)&&(W.disconnect(),Q())},{rootMargin:"600px"});W.observe(L);
