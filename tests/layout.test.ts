import assert from 'node:assert/strict';
import test from 'node:test';
import {scene,stations,destinations,path,isExecutive} from '../frontend/office.js';

test('La planta permite acceder a las zonas comunes desde cada puesto',(t)=>{
  const context={fillRect(){},fillText(){},save(){},restore(){},translate(){}};
  Object.defineProperty(globalThis,'document',{configurable:true,value:{createElement:()=>({getContext:()=>context})}});
  t.after(()=>Reflect.deleteProperty(globalThis,'document'));
  const {blocked}=scene([]);
  const teamStations=stations.filter(([,y])=>y>11);
  assert.equal(teamStations.length,8);
  assert.equal(new Set(teamStations.map(([x,y])=>y*32+x)).size,8);
  for(const [x,y] of teamStations){
    for(const door of [11*32+12,11*32+23]){
      assert.equal(path(y*32+x,door,blocked).at(-1),door);
    }
  }
  for(const [x,y] of [[16,5], ...stations]){
    const home=y*32+x;
    assert(!blocked.has(home));
    for(const goal of destinations){
      const route=path(home,goal,blocked);
      assert.equal(route.at(-1),goal,`Sin ruta desde ${x},${y} a ${goal}`);
      assert(route.every(k=>!blocked.has(k)));
    }
  }
  assert(isExecutive(16,5));
  assert(!isExecutive(3,4));
});
