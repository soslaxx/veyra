// Rotatable orthographic view, with local Natural Earth data.
@group(0) @binding(1) var land: texture_2d<f32>;
struct Params {
    size: vec4f,      // viewport, power centre y, face radius
    motion: vec4f,    // north horizon, hover, press, verified
    palette: vec4f,   // light, accent, alert, earth radius
    cursor: vec4f,
    right: vec4f, up: vec4f, front: vec4f,    // pointer x, y, geographic angle, srgb
}
@group(0) @binding(0) var<uniform> u: Params;
struct Vs { @builtin(position) pos: vec4f, @location(0) uv: vec2f }
@vertex fn vertex(@builtin(vertex_index) n: u32) -> Vs {
    let v = vec2f(f32((n<<1u)&2u),f32(n&2u));
    return Vs(vec4f(2.*v.x-1.,1.-2.*v.y,0.,1.),v);
}
fn geo(hit:vec2f)->vec2f{
    let z=sqrt(max(0.,1.-dot(hit,hit)));
    let rotated=vec3f(hit.x,-hit.y*u.front.w-z*u.up.w,-hit.y*u.up.w+z*u.front.w);
    let lens=rotated.xy*u.right.w/max(0.0001,1.+rotated.z);
    let q=dot(lens,lens);
    let v=(2.*lens.x*u.right.xyz+2.*lens.y*u.up.xyz+(1.-q)*u.front.xyz)/(1.+q);
    return vec2f(atan2(v.x,v.z+0.000001),asin(clamp(v.y,-1.,1.)));
}
fn gaussian(x:f32)->f32{return exp(-x*x);}
fn stroke(d:f32,w:f32)->f32{return 1.-smoothstep(w,w+0.85,abs(d));}
fn dye(n:f32, k:f32)->vec3f{
    var a=vec3f(0.98,0.52,0.23);
    var b=vec3f(0.84,0.35,0.21);
    if(n>0.5){a=vec3f(0.04,0.72,0.87);b=vec3f(0.0,0.55,0.43);}
    if(n>1.5){a=vec3f(0.38,0.145,1.);b=vec3f(0.94,0.068,0.46);}
    if(n>2.5){a=vec3f(1.,0.105,0.042);b=vec3f(0.97,0.025,0.07);}
    return mix(a,b,k);
}
@fragment fn fragment(in:Vs)->@location(0) vec4f{
    let uv=in.uv;
    let dims=u.size.xy;
    let pt=uv*dims;
    let off=pt-vec2f(0.5*dims.x,u.size.z);
    let dark=vec3f(0.07059,0.06667,0.06275);
    let pale=vec3f(1.,0.9725,0.953);
    let light=u.palette.x;
    let bg=mix(dark,pale,light);
    let hover=u.motion.y;
    let down=u.motion.z;
    let live=u.motion.w;
    let earth=u.palette.w;
    let centre=vec2f(0.5*dims.x,earth+u.motion.x);
    let rel=pt-centre;
    let altitude=earth-length(rel);
    let distance=length(off);
    let direction=mix(0.19,0.82,smoothstep(0.02,0.99,uv.x));
    var tint=mix(dye(u.palette.y,direction),vec3f(0.06,0.68,0.56),live*0.81);

    let ice=mix(tint,vec3f(0.73,0.90,1.),0.56);
    let fade=(1.-smoothstep(0.28,0.73,uv.y)) * smoothstep(0.,0.065,uv.y);
    let pitch=clamp(earth*0.008,3.8,6.2);
    let coord=(pt-vec2f(0.5*dims.x,0.))/pitch;
    let cell=floor(coord);
    let within=fract(coord)-0.5;
    let hit=(rel-within*pitch)/earth;
    let angles=geo(hit);
    let ll=vec2f(fract(0.5+angles.x/6.2831853),clamp(0.5-angles.y/3.14159265,0.,0.99999));
    let continent=textureLoad(land,vec2i(ll*vec2f(4096.,2048.)),0).r;
    let density=fract(52.982*fract(dot(cell,vec2f(0.06711056,0.00583715))));
    let point=1.-smoothstep(0.17,0.36,length(within));
    let centrelight=gaussian((uv.x-0.5)*2.65);
    let west=gaussian((uv.x-0.29)*4.5);
    let rim=gaussian(altitude/2.6);
    let atmosphere=gaussian(altitude/30.)*0.47+gaussian(altitude/83.)*0.22+rim*0.6;
    let sky=atmosphere*(0.25+0.75*centrelight);
    let plane=(1.-smoothstep(0.02,0.63,uv.y))*0.2+0.043;
    let glow=gaussian((uv.y-0.28)*3.3);
    let inside=smoothstep(-0.3,1.3,altitude);
    // Fine projected graticule. Coordinates here are continuous to avoid aliasing.
    let g=rel/earth;
    let l=geo(g);
    let grid=abs(fract(l*3.8197186+0.5)-0.5);
    let lines=1.-smoothstep(0.0007,0.005,min(grid.x,grid.y));
    let dots=point*continent*inside*(0.58+0.42*density)*(0.58+0.32*glow);
    let glowline=gaussian(altitude/0.8)*0.67;
    let ocean=(tint*plane+ice*0.053*lines)*inside;
    let star=step(0.995,density)*gaussian(length(within)*7.)*(1.-inside);
    let space=bg+star*vec3f(0.09,0.12,0.16);
    let lights=mix(tint,ice,0.61+west*0.2)*dots;
    let shine=sky*tint+glowline*ice*(0.25+0.75*centrelight);
    let shade=smoothstep(0.016,0.26,distance/dims.y)*0.58+0.42;
    let night=space+shine+(ocean+lights)*shade;
    let day=bg-(1.-tint)*(sky*0.38+inside*0.055+lines*0.055*inside+dots*0.74);
    // Keep the land pattern out of the letterforms without a flat backing panel.
    let typeband=smoothstep(u.size.w+9., u.size.w+42., off.y);
    let vignette=1.-0.87*typeband*gaussian(off.x/min(240.,dims.x*0.52));
    var col=mix(bg,mix(night,day,light),fade*vignette*(0.46+0.24*live));
    let radius=u.size.w;
    if(radius>1.){
        let s=radius*(1.+0.034*hover-0.043*down);
        let r=length(off);
        let local=off/s;
        let a=atan2(local.x,-local.y+0.00001);
        let accent=mix(tint,vec3f(1.),0.42);
        let edge=r-s*(1.+0.022*cos(16.*a+0.45*hover));
        let halo=gaussian(edge/36.);
        col+=tint*0.095*halo*(1.-light);
        let tonal=mix(bg,accent,0.19+0.06*hover+0.025*(1.-local.y));
        let disk=mix(tonal,accent,live*0.82);
        col=mix(col,disk,1.-smoothstep(-0.75,0.65,edge));
        col=mix(col,mix(accent,tint*0.63,light),stroke(edge+0.55,0.55)*(0.6+hover*0.28));
        // Round stroke caps for the power glyph, without a gap where the arcs meet.
        let v=local*1.52-vec2f(0.,0.018);
        let arc=select(abs(length(v)-0.302),length(vec2f(abs(v.x)-0.189,v.y+0.236)),v.y < -1.248*abs(v.x));
        let bar=length(vec2f(v.x,v.y-clamp(v.y,-0.38,-0.028)));
        let dist=(min(arc,bar)-0.036)*s/1.52;
        let ink=mix(mix(vec3f(1.,0.96,0.93),vec3f(0.18,0.14,0.11),light),vec3f(0.04,0.19,0.16),live);
        col=mix(col,ink,1.-smoothstep(-0.49,0.49,dist));
    }
    let noise=fract(52.982*fract(dot(in.pos.xy,vec2f(0.06711056,0.00583715))))-0.5;
    col=clamp(col+noise*(0.007+glow*0.010),vec3f(0.),vec3f(1.));
    if(u.cursor.w>0.5){col=pow((col+0.055)/1.055,vec3f(2.4));}
    return vec4f(col,1.);
}
