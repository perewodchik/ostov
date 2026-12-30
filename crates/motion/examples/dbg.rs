use creature::glam::*;use creature::plan::*;use creature::rig::*;use creature::*;use motion::*;
fn main(){let mut g=zoo::hunter();g.fix(5);let c=Creature::new(&g,Pose::STILL,0.02);let mut w=Walker::new(Rest::new(&g,&c));let v=w.speeds().1;
for l in &w.rest.limbs{println!("{} hip {:?} ball {:?} span {}",l.side,l.hip,l.ball,l.hip.distance(l.knee)+l.knee.distance(l.ankle)+l.ankle.distance(l.ball));}
let mut d=Drive{vel:Vec3::Z*v,..Default::default()};
for k in 0..260{d.pos+=d.vel/60.;let p=w.probes(&d);w.step(1./60.,&d,&vec![0.;p.len()]);if k>200{let s:Vec<String>=(0..4).map(|i|{let (q,dn)=w.sole(i);format!("{}{:.2}/{:.2}",if dn{"_"}else{"^"},q.z-w.rest.limbs[i].hip.z,q.y)}).collect();println!("{k} {}",s.join("  "));}}}
