import assert from 'node:assert/strict';
import test from 'node:test';
import {scene,stations,executiveStations,destinations,path,isExecutive,OFFICE_WIDTH} from '../frontend/office.js';

test('La planta permite acceder a las zonas comunes desde cada puesto',(t)=>{
  const fills:number[][]=[];
  const context={fillRect(...args:number[]){fills.push(args)},fillText(){},save(){},restore(){},translate(){}};
  Object.defineProperty(globalThis,'document',{configurable:true,value:{createElement:()=>({getContext:()=>context})}});
  t.after(()=>Reflect.deleteProperty(globalThis,'document'));
  const {blocked}=scene([]);
  const teamStations=stations.filter(([,y])=>y>11);
  assert.equal(teamStations.length,10);
  assert.deepEqual(teamStations.filter(([,y])=>y===14).map(([x])=>x),[12,16,20,24,28]);
  assert.equal(new Set(teamStations.map(([x,y])=>y*OFFICE_WIDTH+x)).size,10);
  assert(blocked.has(11*OFFICE_WIDTH+23));
  assert(!blocked.has(11*OFFICE_WIDTH+12));
  assert(!blocked.has(11*OFFICE_WIDTH+28));
  for(const [x,y] of teamStations){
    for(const door of [11*OFFICE_WIDTH+12,11*OFFICE_WIDTH+28]){
      assert.equal(path(y*OFFICE_WIDTH+x,door,blocked).at(-1),door);
    }
  }
  assert.equal(executiveStations.length,4);
  for(const y of [37,302])assert(fills.some(([x,top,w])=>x===916&&top===y&&x+w===OFFICE_WIDTH*24-6));
  for(const y of [186,258])assert(fills.some(([x,top,w])=>x===42*24&&top===y&&x+w===OFFICE_WIDTH*24));
  assert(blocked.has(8*OFFICE_WIDTH+43));
  assert(blocked.has(11*OFFICE_WIDTH+43));
  assert(!blocked.has(5*OFFICE_WIDTH+43));
  assert(blocked.has(4*OFFICE_WIDTH+34));
  assert(!blocked.has(6*OFFICE_WIDTH+35));
  for(const [x,y] of [[16,5], ...stations, ...executiveStations]){
    const home=y*OFFICE_WIDTH+x;
    assert(!blocked.has(home));
    for(const goal of destinations){
      if(goal===home)continue;
      const route=path(home,goal,blocked);
      assert.equal(route.at(-1),goal,`Sin ruta desde ${x},${y} a ${goal}`);
      assert(route.every(k=>!blocked.has(k)));
    }
  }
  assert(isExecutive(16,5));
  assert(!isExecutive(3,4));
  assert(!isExecutive(27,5));
});
