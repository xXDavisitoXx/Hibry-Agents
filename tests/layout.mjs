import assert from 'node:assert/strict';
import test from 'node:test';
import {scene,stations,destinations,path,isExecutive} from '../web/office.js';

test('La planta permite acceder a las zonas comunes desde cada puesto',()=>{
  const context={fillRect(){},fillText(){},save(){},restore(){},translate(){}};
  globalThis.document={createElement:()=>({getContext:()=>context})};
  const {blocked}=scene([]);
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
