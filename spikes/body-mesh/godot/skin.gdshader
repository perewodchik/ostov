shader_type spatial;
render_mode blend_mix, cull_back, diffuse_burley, specular_schlick_ggx;
uniform vec3 back_color : source_color = vec3(0.20, 0.17, 0.11);
uniform vec3 belly_color : source_color = vec3(0.62, 0.50, 0.34);
varying vec3 rp; varying vec3 rn;
float h(vec3 p){ p = fract(p*0.3183099+.1); p *= 17.0; return fract(p.x*p.y*p.z*(p.x+p.y+p.z)); }
float n(vec3 x){ vec3 i=floor(x), f=fract(x); f=f*f*(3.0-2.0*f);
 return mix(mix(mix(h(i),h(i+vec3(1,0,0)),f.x),mix(h(i+vec3(0,1,0)),h(i+vec3(1,1,0)),f.x),f.y),
 mix(mix(h(i+vec3(0,0,1)),h(i+vec3(1,0,1)),f.x),mix(h(i+vec3(0,1,1)),h(i+vec3(1,1,1)),f.x),f.y),f.z); }
float fbm(vec3 p){ return n(p)*.5+n(p*2.1)*.25+n(p*4.3)*.125+n(p*8.7)*.0625; }
// клеточный узор: чешуя
float cell(vec3 p){ vec3 i=floor(p), f=fract(p); float a=9.,b=9.;
 for(int x=-1;x<=1;x++)for(int y=-1;y<=1;y++)for(int z=-1;z<=1;z++){ vec3 g=vec3(float(x),float(y),float(z));
 vec3 r=g+vec3(h(i+g),h(i+g+7.),h(i+g+13.))-f; float d=dot(r,r); if(d<a){b=a;a=d;}else if(d<b)b=d; } return sqrt(b)-sqrt(a); }
float height(vec3 p){ return smoothstep(0.0,0.35,cell(p*34.0))*0.0035 + fbm(p*9.0)*0.006; }
void vertex(){ rp = CUSTOM0.xyz; rn = NORMAL; }
void fragment(){
 float up = smoothstep(-0.55, 0.45, rn.y + (fbm(rp*3.0)-.45)*.9);
 float bands = smoothstep(.42,.58, fbm(rp*vec3(2.,2.,7.)+3.0));
 vec3 c = mix(belly_color, back_color, up);
 c = mix(c, c*0.38, bands*up*.8);
 float s = smoothstep(0.0,0.25,cell(rp*34.0));
 ALBEDO = c*mix(.62,1.05,s)*(0.8+.4*fbm(rp*14.));
 ROUGHNESS = mix(.85,.48,s); SPECULAR = .45;
 vec3 e = vec3(.0025,0.,0.); float h0=height(rp);
 vec3 g = vec3(height(rp+e.xyy)-h0, height(rp+e.yxy)-h0, height(rp+e.yyx)-h0)/e.x;
 vec3 nn = normalize(rn - (g - dot(g,rn)*rn)*0.9);
 vec3 d = nn - normalize(rn);
 NORMAL = normalize(NORMAL + (VIEW_MATRIX*vec4(d,0.)).xyz);
 SSS_STRENGTH = .25;
}
