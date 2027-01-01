import assert from 'node:assert/strict';
import test from 'node:test';
import {scene,stations,executiveStations,destinations,path,isExecutive,OFFICE_WIDTH} from '../frontend/office.js';

test('La planta permite acceder a las zonas comunes desde cada puesto',(t)=>{
  const context={fillRect(){},fillText(){},save(){},restore(){},translate(){}};
  Object.defineProperty(globalThis,'document',{configurable:true,value:{createElement:()=>({getContext:()=>context})}});
  t.after(()=>Reflect.deleteProperty(globalThis,'document'));
  const {blocked}=scene([]);
  const teamStations=stations.filter(([,y])=>y>11);
  assert.equal(teamStations.length,8);
  assert.equal(new Set(teamStations.map(([x,y])=>y*OFFICE_WIDTH+x)).size,8);
  for(const [x,y] of teamStations){
    for(const door of [11*OFFICE_WIDTH+12,11*OFFICE_WIDTH+23]){
      assert.equal(path(y*OFFICE_WIDTH+x,door,blocked).at(-1),door);
    }
  }
  assert.equal(executiveStations.length,4);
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
  assert(!isExecutive(35,5));
});
