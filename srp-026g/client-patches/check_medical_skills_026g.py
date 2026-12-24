#!/usr/bin/env python3
"""Native medical hook checks over constructed player/item fixtures.

Runs the generated entries and Rust in Unicorn, including the native modifier
getter, pool lookup, healing/reset and core player lookup. Effect rendering and
pool notifications are stubs; this is not a played match or a full world load.
Usage: python check_medical_skills_026g.py ORIGINAL_EXE
"""
import struct
import sys
from unicorn import UC_HOOK_CODE, UC_PROT_ALL
from unicorn.x86_const import *
import patch_026g as base
from check_artefacts_026g import Game, MEMORY, STACK, PLAYER, KITS, STOP, REGISTER, HOLDER_VT, DM, config_bytes, \
    SPRING, PASSIVE_LINK, ACTIVE_LINK, STAGGER, MOVEMENT

MEDKIT_VTABLE=0xA1C79C

REGISTER['ebp']=UC_X86_REG_EBP
REGISTER['esp']=UC_X86_REG_ESP

def bits(value): return struct.unpack('<I',struct.pack('<f',value))[0]
def close(a,b): assert abs(a-b)<0.0001,(a,b)

LOG_OPEN_SLOT = 0x870048                  # CreateFileA's import slot (the patches' log)
THREAD_ID_SLOT = 0x870118                 # GetCurrentThreadId's import slot (the log's one writer)

LIFEBONE_VT = 0xA05FE4  # the image's Lifebone vtable: an artefact's kind (vostok::artefact::kind)
class MedicalGame(Game):
    def __init__(self,data,padding=0):
        super().__init__(data)
        self.emu.mem_map(MEMORY+0x100000,0x200000,UC_PROT_ALL)
        self.next += padding
        self.effects=[]
        self.effect_instances=[]
        self.emitted=[]
        self.clocks=[]
        self.emit_stub=STOP+0x2000
        self.emu.mem_write(self.emit_stub,b'\xc2\x0c\x00')
        self.emu.hook_add(UC_HOOK_CODE,self.emit,begin=self.emit_stub,end=self.emit_stub)
        self.emu.hook_add(UC_HOOK_CODE,self.effect,begin=0x2de090,end=0x2de090)
        # The patches' log (srp_patches.log): CreateFileA fails (mov eax,-1; ret 1Ch), nothing written.
        self.emu.mem_write(STOP+0x2100,b'\xb8\xff\xff\xff\xff\xc2\x1c\x00');self.word(LOG_OPEN_SLOT,STOP+0x2100)
        # The log's writer asks whose line it is: GetCurrentThreadId (mov eax,1; ret), one thread.
        self.emu.mem_write(STOP+0x2110,b'\xb8\x01\x00\x00\x00\xc3');self.word(THREAD_ID_SLOT,STOP+0x2110)
        self.core=self.block(0x19000)
        self.places=self.block(20*0x30)
        self.word(self.core+0x18458,self.places)
        self.word(self.core+0x1845c,self.places+20*0x30)
        self.pools={}
        self.player(0,0,(0,0,0),PLAYER,KITS)
    def activate(self,item,time):
        """A press that fires this copy alone, without its kind's own active and its own glow; it has as many uses spent
        as after it. False if it is one too many of its kind to fire: here it
        is active all the same."""
        inventory=self.read(item+0x250)
        others=[at for at in (self.read(inventory+0x10c+4*slot) for slot in range(13,19)) if at not in (0,item)]
        uses=bytes(self.emu.mem_read(item+0x286,2))
        self.emu.mem_write(item+0x286,struct.pack('<H',max(int.from_bytes(uses,'little')-1,0)))
        for at in others:self.word(at+0x24c,0)
        self.word(item+0x280,3);self.word(item+0x28c,0)
        with self.without((self.read(self.read(item)+0x80),4),(0x313350,8)):self.call(0x313300,(1,time),ecx=item)
        for at in others:self.word(at+0x24c,1)
        fired=self.read(item+0x280)==4
        self.word(item+0x280,4)
        self.emu.mem_write(item+0x286,uses)
        return fired
    def emit(self,emu,address,size,_):
        # Native resource emit (0x329050) runs; only the renderer's emitter is
        # substituted. Each emission owns a new mutable effect with count 1.
        esp=emu.reg_read(UC_X86_REG_ESP)
        assert self.read(esp+8)==bits(0) and self.read(esp+12)==bits(1)
        effect=self.block(0x60)
        self.word(effect+0x1c,1)
        self.word(self.read(esp+4),effect)
        self.emitted.append(effect)
    def effect_resource(self):
        resource=self.block(0x120);emitter=self.block(4);vtable=self.block(0x30)
        self.word(emitter,vtable);self.word(vtable+0x20,self.emit_stub)
        self.word(vtable+0x28,self.emit_stub+0x20)
        self.emu.mem_write(self.emit_stub+0x20,b'\xc2\x04\x00')
        self.word(resource+0x108,emitter);self.word(resource+0x114,bits(1))
        return resource
    def effect(self,emu,address,size,_):
        self.effects.append(emu.reg_read(UC_X86_REG_EDI)-0x358)
        esp=emu.reg_read(UC_X86_REG_ESP)
        effect=self.read(self.read(esp+4))
        self.clocks.append(self.read(esp+20))
        # Reject the original bug: adding the source's live instance again.
        assert effect in self.emitted and effect not in self.effect_instances
        self.effect_instances.append(effect)
        self.word(effect+0x1c,self.read(effect+0x1c)+1)  # native add retains
        emu.reg_write(UC_X86_REG_EIP,self.read(esp))
        emu.reg_write(UC_X86_REG_ESP,esp+24)
    def player(self,place,team,position,at=None,profile=None):
        at=at or self.block(0xf500); profile=profile or self.block(0x4700)
        self.word(at+0xd0,10);self.word(at+0x6b8,profile)
        self.word(at+0x120,self.core);self.word(profile+0x45ec,team)
        self.emu.mem_write(at+0x114,bytes([place,0]));self.emu.mem_write(at+0x33c,b'\1\0\0\1')
        self.emu.mem_write(at+0x43c,struct.pack('<fff',*position))
        model=self.block(0x500);self.word(at+0x2e0,model);self.word(model+0x3b0,at)
        self.pools[at]={}
        for name,maximum in [('body',1),('head',.4),('pain',1),('left_hand',.5),('right_hand',.5),('left_leg',.5),('right_leg',.5)]:
            self.pool(at,name,maximum)
        self.word(self.places+place*0x30,at)
        self.word(self.core+0x18fd8,self.read(self.core+0x18fd8)|(1<<place))
        return at
    def pool(self,at,name,maximum):
        """One more part of a player's body, the last of them."""
        model,pools=self.read(at+0x2e0),self.pools[at]
        pool=self.block(0x400);text=self.block(16);self.emu.mem_write(text,name.encode()+b'\0')
        self.word(pool+0x80,text);self.word(pool+0x7c,model)
        for off in [0x9c,0xa0,0xb4]:self.word(pool+off,bits(maximum))
        self.word(pool+0xac,8000)
        self.word(list(pools.values())[-1] if pools else model+0x110,pool)
        pools[name]=pool
    def ranks(self,encoded,slot=43):
        kit=self.emu.mem_read(PLAYER+0x115,1)[0]
        self.word(KITS+0xf4+kit*0x704+slot*4,bits(encoded))
    def combo(self,encoded):self.ranks(encoded,45)
    def sprint(self,price):
        """What a second of sprinting takes of the player's stamina, `price` its config's: a tick of it (0x329790)."""
        at,kit=PLAYER+0x6c0,self.emu.mem_read(PLAYER+0x115,1)[0]
        self.emu.mem_write(at,struct.pack('<10f',100,price,0,0,0,0,0,1,0,0))
        self.word(at+0x48,KITS+0xf4+kit*0x704);self.word(at+0x6c,bits(100));self.word(at+0x70,10000)
        self.call(0x329790,(11000,1,1),eax=at)
        return 100-self.float(at+0x6c)
    def carried(self,pain,active,slot=5):
        # A medicine in the player's own inventory slot (player+10Ch, its 23
        # slots at +10Ch..+168h), with the native medkit vtable and activity.
        inventory=self.read(PLAYER+0x10c)
        if not inventory:inventory=self.block(0x200);self.word(PLAYER+0x10c,inventory)
        item=self.medkit(pain,not pain);self.word(item,MEDKIT_VTABLE)
        self.emu.mem_write(item+0x2b0,bytes([int(active)]))
        self.word(inventory+0x10c+slot*4,item)
        return item
    def healing(self,pools,active,slot=7):
        # A carried drug whose data/influences heal `pools` (medkit+280h, 14h a
        # record, its pool's name inline at +0, the amount at +10h), beside the
        # medkit template's other pools at 0 as the real configs keep them:
        # ('infection',) the antitoxin.
        item=self.carried(False,active,slot)
        template=['head','body','pain','left_hand','right_hand','left_leg','right_leg']
        names=template+[p for p in pools if p not in template]
        records=self.block(0x14*len(names))
        for i,name in enumerate(names):
            self.emu.mem_write(records+0x14*i,name.encode()+b'\0')
            self.word(records+0x14*i+0x10,bits(.5 if name in pools else 0))
        self.word(item+0x280,records);self.emu.mem_write(item+0x288,bytes([len(names)]))
        self.word(item+0x284,self.block(4*len(names)))
        return item
    def press(self,item,duration,delay):
        """The player presses it (medkit::action 0x33D700): the active time and the use time it gets."""
        entry=self.block(0x300)
        for at,value in ((0x248,self.core),(0x25c,entry),(0x29c,duration),(0x2a0,bits(1)),(0x2a4,delay)):self.word(item+at,value)
        self.call(0x33d700,(1,5000),ecx=item)
        assert self.emu.mem_read(item+0x2b0,1)==b'\1'
        return self.read(item+0x2a8),self.read(item+0x2ac)
    def works(self):
        """How many drugs work: the nodes of the kit's list 3."""
        kit=self.emu.mem_read(PLAYER+0x115,1)[0]
        return self.read(KITS+0xf4+kit*0x704+0x110+3*0x14)
    def tick_drug(self,item,ms=50):
        self.call(0x33d790,(ms,5000,1),ecx=item)
    def stop(self,item):
        """Its use ends, as when its user dies."""
        self.emu.mem_write(PLAYER+0x33c,b'\0');self.tick_drug(item);self.emu.mem_write(PLAYER+0x33c,b'\1')
        assert self.emu.mem_read(item+0x2b0,1)==b'\0' and self.works()==0
    def load(self,item,left):
        """A world has it in use, `left` ms of its active time left (medkit::deserialize 0x33DCA0)."""
        self.word(PLAYER+0x10c,self.read(item+0x250))
        kit=self.emu.mem_read(PLAYER+0x115,1)[0]
        saved=struct.pack('<f3BBII',1,0,kit,5,1,left,0);text=self.block(0x20);self.emu.mem_write(text,saved)
        reader=self.block(12);self.emu.mem_write(reader,struct.pack('<3I',text,text,len(saved)))
        self.call(0x33dca0,(reader,0,0),ecx=item)
        assert self.read(reader+4)==text+len(saved)
    def crouch(self,effective):
        # player+494h -> bt_character_controller -> its Bullet controller +201h
        wrapper=self.read(PLAYER+0x494)
        if not wrapper:
            wrapper=self.block(8);self.word(PLAYER+0x494,wrapper);self.word(wrapper,self.block(0x300))
        self.emu.mem_write(self.read(wrapper)+0x201,bytes([int(effective)]))
    def medkit(self,pain=True,heal=False):
        item=self.block(0x400);inventory=self.block(0x200)
        self.word(inventory+0x174,PLAYER+0x108);self.word(item+0x250,inventory)
        self.emu.mem_write(item+0x288,bytes([int(heal)]));self.emu.mem_write(item+0x27c,b'\xff');self.word(item+0x2bc,3)
        if pain:
            protection=self.block(0x90);self.word(item+0x294,protection)
            self.emu.mem_write(item+0x298,b'\1');self.emu.mem_write(protection+0x70,b'pain\0')
            self.word(protection+0x84,bits(.9))
        return item
    def step(self,site,span,xmm=0,stack=(),**regs):
        self.emu.reg_write(UC_X86_REG_ESP,STACK-0x100)
        for i,v in enumerate(stack):self.word(STACK-0x100+4*i,v)
        self.emu.reg_write(UC_X86_REG_XMM0,bits(xmm))
        for name,value in regs.items():self.emu.reg_write(REGISTER[name],value)
        self.emu.emu_start(site,site+span,count=2_000_000)
        if self.emu.reg_read(UC_X86_REG_EIP)!=site+span:
            print('registers', {name:hex(self.emu.reg_read(reg)) for name,reg in REGISTER.items()})
            print('pools', [(name,hex(at),hex(self.read(at))) for name,at in self.pools[PLAYER].items()])
        assert self.emu.reg_read(UC_X86_REG_EIP)==site+span, (hex(site), hex(self.emu.reg_read(UC_X86_REG_EIP)))
        return struct.unpack('<f',(self.emu.reg_read(UC_X86_REG_XMM0)&0xffffffff).to_bytes(4,'little'))[0]

def check_particle_capacity(data):
    g=MedicalGame(data)
    query=g.block(0x120);fallback=g.block(64);resolved=g.block(64)
    g.word(query+0xf8,fallback)
    for requested,override,initial,expected in [
        ('artefact_lifebone',None,1,20),('artefact_lifebone',None,30,30),
        ('artefact_onyx',None,1,20),('artefact_lifebone','artefact_spring',1,20),('artefact_spring',None,1,20),
        ('artefact_rattle',None,1,20),('artefact_coil',None,1,1),('unused','artefact_lifebone',1,20)]:
        g.emu.mem_write(fallback,requested.encode()+b'\0')
        g.word(query+0xfc,resolved if override else 0)
        if override:g.emu.mem_write(resolved,override.encode()+b'\0')
        g.step(0x2ec81e,5,ebx=query,esi=initial)
        assert g.emu.reg_read(UC_X86_REG_ESI)==expected,(requested,override,expected)
    # Exercise the actual particle emitter's free -> active -> free transitions,
    # including the pop that crashed. Only allocation of the outer effect and
    # renderer work are outside these native slices. All 20 instances coexist.
    emitter=g.block(0x150);active=g.block(80);free=g.block(80)
    for off,value in [(0x120,active),(0x124,active),(0x128,active+80),
                      (0x12c,free),(0x130,free+80),(0x134,free+80)]:g.word(emitter+off,value)
    particles=[g.block(0x100) for _ in range(20)]
    for i,particle in enumerate(particles):g.word(particle+0xd0,10);g.word(free+4*i,particle)
    out=g.block(4)
    for i in range(20):
        g.step(0x29a250,0x51,stack=(STOP,out,bits(0),bits(1)),edi=emitter)
        assert g.read(emitter+0x130)==free+4*(19-i)
        assert g.read(emitter+0x124)==active+4*(i+1)
    # Arbitrary destruction order, then a second activation: returned resources
    # must be reusable, including during rollback/re-simulation.
    effect=g.block(0x40)
    for particle in particles[::2]+particles[1::2]:
        g.word(effect+0x30,particle)
        g.step(0x29a33e,0x7e,eax=effect,edi=emitter)
    assert g.read(emitter+0x130)==free+80 and g.read(emitter+0x124)==active
    for i in range(20):g.step(0x29a250,0x51,stack=(STOP,out,bits(0),bits(1)),edi=emitter)
    print('Larkspur pool: targeted cook capacity; 20 simultaneous native particle claims, arbitrary returns, repeated claims: PASS')

def run(data,padding=0,kit=0):
    # Execute the full native profile getter with real skill sums. Its equipment
    # slots are empty; the epilogue is also exercised for every modifier index.
    g=MedicalGame(data,padding)
    for slot in range(23): g.word(KITS+0x98+slot*4,0xffff)
    for index in [15,17]:
        for total in [0,1,4,5,6,7,20]:
            g.word(KITS+0xf4+index*4,bits(total-1))
            g.call(0x2f7660,(bits(1),KITS,0),eax=0,ecx=index)
            actual=struct.unpack('<f',(g.emu.reg_read(UC_X86_REG_XMM0)&0xffffffff).to_bytes(4,'little'))[0]
            close(actual,min(total,6 if index==15 else 5))
            assert g.emu.reg_read(UC_X86_REG_ESP)==STACK-0x100-12
    for index in [14,16,57]:
        g.word(KITS+0xf4+index*4,bits(9))
        g.call(0x2f7660,(bits(1),KITS,0),eax=0,ecx=index)
        actual=struct.unpack('<f',(g.emu.reg_read(UC_X86_REG_XMM0)&0xffffffff).to_bytes(4,'little'))[0]
        close(actual,10)
    # Native artifact allocation shares the same six inventory positions.
    inventory=g.block(0x200)
    for first in range(13,19):
        for requested in [0,1,3,9]:
            g.step(0x2fd214,0x97,xmm=requested,stack=(0,0,0,0,0,0,0,first),edi=inventory)
            assert g.read(inventory+0x16c)&255 == min(requested,19-first)
            assert g.read(inventory+0x168) == inventory+0x10c+first*4
    print('six pockets, five units per pocket, and six combined supply/artifact positions: PASS')
    g=MedicalGame(data,padding)
    g.emu.mem_write(PLAYER+0x115,bytes([kit]))
    g.emu.mem_write(g.places+0xc,bytes([kit]))
    g.word(g.places+kit*4,PLAYER)
    item=g.medkit();healing=g.medkit(False,True);other=g.medkit(False,False)
    # Potent Painkiller 0..3 (4..7 refused: no skill at all), Fast Bandaging
    # 0..2 (3 refused), each with the other at its own top rank.
    for rank in range(8):
        painkiller=rank if rank<=3 else 0
        g.ranks(rank|(2<<3))
        bandaging=2 if rank<=3 else 0
        whole=10000+(0,5000,6000,7000)[painkiller]
        assert g.press(item,10000,0)==(whole,0) and g.works()==0
        g.tick_drug(item);assert g.works()==1              # a tick knows the active time as whole, and it begins
        g.stop(item)                                       # the end finds it begun
        for left,works in ((whole,0),(whole-1,1)):         # a load too
            g.load(item,left);assert g.works()==works,(rank,left)
            g.stop(item)
        assert g.press(healing,1000,1000)==(1000,1000-50*bandaging)
        assert g.press(other,1000,1000)==(1000,1000)
        g.stop(healing);g.stop(other)
        hit=g.block(0x50);damage=g.block(4);pierce=g.block(4);name=g.block(16)
        g.emu.mem_write(name,b'pain\0');g.word(hit,name);g.word(damage,bits(.5));g.word(pierce,bits(.3))
        g.call(0x33db30,(hit,damage,pierce),ecx=item)
        close(g.float(damage),.5*.9);close(g.float(pierce),.3)
    for rank in range(8):
        g.ranks(3|(rank<<3))
        assert g.press(healing,1000,1000)==(1000,1000-50*rank if rank<=2 else 1000)
        g.stop(healing)
    # Metabolism 3 ranks of 0.5 s (4 refused: no skill at all).
    g.ranks((4<<6)|(5<<17)|(3<<12))
    g.step(0x2d706f,7,ebp=PLAYER)
    assert all(g.read(pool+0xac)==8000 for pool in g.pools[PLAYER].values())
    g=MedicalGame(data,padding)
    g.emu.mem_write(PLAYER+0x115,bytes([kit]))
    g.emu.mem_write(g.places+0xc,bytes([kit]))
    g.word(g.places+kit*4,PLAYER)
    g.ranks((3<<6)|(5<<17)|(3<<12))
    g.step(0x2d706f,7,ebp=PLAYER)
    for name,pool in g.pools[PLAYER].items():
        assert g.read(pool+0xac)==6500
        if name.endswith(('hand','leg')):
            close(g.float(pool+0x9c),.75);close(g.float(pool+0xa0),.75)
    # Native respawn reset restores the derived maximum, without compounding.
    limb=g.pools[PLAYER]['left_hand']
    for _ in range(3):
        g.word(limb+0xa0,bits(.1))
        g.call(0x32ac90,eax=limb)
        close(g.float(limb+0xa0),.75);close(g.float(limb+0x9c),.75)
    body=g.pools[PLAYER]['body']
    for health,expected in [(1,4),(.3,4),(.29,4.6),(.19,4.6),(0,4)]:
        g.word(body+0xa0,bits(health));close(g.step(0x2dbc91,5,xmm=4,ebx=PLAYER,ebp=STACK+0x40),expected)
    g.emu.mem_write(PLAYER+0x33e,b'\0');g.step(0x32a460,8,xmm=.4,esi=body)
    assert g.emu.mem_read(PLAYER+0x33e,1)==b'\1'
    g.emu.mem_write(PLAYER+0x33e,b'\0');g.step(0x32a28b,8,xmm=.1,ebp=body)
    assert g.emu.mem_read(PLAYER+0x33e,1)==b'\1'
    # Medic is Cascade's Larkspur share: Cascade's 6 m (was 5 m), the edge included.
    ally=g.player(1,0,(0,6,0));far=g.player(2,0,(6.01,0,0));enemy=g.player(3,1,(1,0,0));dead=g.player(4,0,(1,0,0))
    g.emu.mem_write(dead+0x33c,b'\0')
    hit=g.block(0x50)
    # Brothers in Arms, one rank (its three bits at 21): a teammate's hit does half its damage;
    # 2..7 are refused (no skill at all) and the hit stays whole. The attacker is the hit's place
    # byte (+44h); check_brothers_in_arms_026g.py deals the hits through the game's own path.
    for rank in range(8):
        g.ranks(rank<<21)
        for place,halved in [(0,.8),(1,.4),(2,.4),(3,.8),(19,.8),(0xff,.8)]:
            g.emu.mem_write(hit+0x44,bytes([place]))
            g.step(0x2e50c7,5,stack=(0,0,bits(.8)),edi=g.read(PLAYER+0x2e0),esi=hit)
            close(g.float(STACK-0x100+8),halved if rank==1 else .8)
    assert all(g.read(p+0xd0)==10 for p in [PLAYER,ally,far,enemy,dead])
    item=g.block(0x500);g.word(item,LIFEBONE_VT)
    for at in [PLAYER,ally,far,enemy,dead]:
        for name in g.pools[at]:g.word(g.pools[at][name]+0xa0,bits(.1))
    resource=g.effect_resource();g.word(item+0x290,resource);g.word(item+0x494,3000)
    inventory=g.block(0x200);g.word(item+0x250,inventory);g.word(inventory+0x174,PLAYER+0x108)
    second=g.player(5,0,(1,0,0))
    source_effect=g.block(0x60);source_slot=g.block(4);g.word(source_slot,source_effect)
    g.word(source_effect+0x1c,1)
    for skill, inserted in [(0,1),(1<<20,1),(1<<20,0)]:
        # Native restoration clears +33F without changing the active roster or
        # serialized life state. Every peer must still choose the same allies.
        for at in [PLAYER,ally,second]:g.emu.mem_write(at+0x33f,bytes([inserted]))
        g.ranks(skill);g.effects.clear()
        assert g.activate(item,1234)
        assert g.effects==([ally,second] if skill else []),g.effects
        assert g.read(source_effect+0x1c)==1
        assert all(g.read(e+0x1c)==1 for e in g.emitted)  # guard released its ref
        assert all(g.read(e+0x10)==resource for e in g.emitted)  # native metadata
    assert len(g.effect_instances)==4 and len(set(g.effect_instances))==4
    assert len(set(g.clocks))==1
    clock=g.clocks[0]
    assert clock not in [at+0x394 for at in [PLAYER,ally,second]]
    assert g.read(clock+4)==0xffffffff
    assert all(g.float(e+0x24)==3 for e in g.emitted)
    # Exercise the real callback entry/return and the native local calculator
    # codec. Playback freezes at interval/time zero, like the source artefact,
    # until the independently serialized start+length expire. No source access.
    node=g.block(0x50);out=g.block(12)
    for duration in [3000,5000,6500]:
        effect=g.emitted[0];g.word(effect+0x24,bits(duration/1000))
        for start in [1234,0xfffffff0]:
            g.word(node,effect);g.word(node+0x18,start)
            for elapsed in [0,999,1000,duration-1,duration,duration+50]:
                now=(start+elapsed)&0xffffffff
                g.call(g.read(g.read(clock)),(out,node,start,now),ecx=clock)
                assert g.read(out)==0 and g.float(out+4)==0
                assert g.emu.mem_read(out+8,1)==bytes([int(elapsed>=duration)])
                assert g.emu.reg_read(UC_X86_REG_EAX)==out
    # A restored native effect retains its saved length and its clock pointer.
    # Execute native pointer-decoding slice (local visual stream) and callback.
    writer=g.block(24);buffer=g.block(16);payload=g.block(64)
    g.word(writer+0x14,buffer);g.word(buffer+4,payload);g.word(buffer+8,64)
    g.step(0x2ddc63,0x2b,ebx=node,esi=writer)
    g.call(0x2efd00,(clock,),esi=writer)
    assert g.read(buffer+0xc)==9
    assert g.read(payload)==bits(6.5)
    assert g.emu.mem_read(payload+4,1)==b'\xff' and g.read(payload+5)==clock
    restored=g.block(0x60);g.word(restored+0x24,g.read(payload));g.word(node,restored)
    reader=g.block(16);payload+=5;g.word(reader+4,payload)
    g.step(0x2ddf1c,0x41,eax=payload,ecx=clock,esi=reader)
    assert g.read(STACK-0x100+0x18)==clock and g.read(reader+4)==payload+4
    g.word(node+0x18,100)
    for now,ended in [(6599,0),(6600,1)]:
        g.call(g.read(g.read(clock)),(out,node,100,now),ecx=clock)
        assert g.emu.mem_read(out+8,1)==bytes([ended])
    # Ordinary clocks must continue through the unchanged native calculation.
    normal=g.block(8);g.word(normal,g.read(clock));interval=g.block(8)
    g.word(interval+4,bits(1));g.word(node+0x10,1);g.word(node+0x14,interval)
    g.word(node+0x1c,0);g.word(node+0x20,bits(0))
    for elapsed in [500,1000]:
        g.call(g.read(g.read(normal)),(out,node,0,elapsed),ecx=normal)
        close(g.float(out+4),min(elapsed/1000,1))
        assert g.emu.mem_read(out+8,1)==bytes([int(elapsed>=1000)])
    print('Medic clock: full activation duration, wrapping time, local pointer restore, ordinary clocks unchanged: PASS')
    print('Medic: insertion-independent recipients; independent native resource emission; retained references balanced: PASS')
    for at in [PLAYER,far,enemy,dead]:close(g.float(g.pools[at]['body']+0xa0),.1)
    # Every body part of a recipient is full, the limbs too (the owner, 2026-11-14).
    for name in g.pools[ally]:close(g.float(g.pools[ally][name]+0xa0),g.float(g.pools[ally][name]+0x9c))
    assert all(g.read(p+0xd0)==10 for p in [PLAYER,ally,far,enemy,dead])
    # The old visual-helper hook was reachable from native deserialize. Running
    # that exact point again must not heal or emit additional teammate effects.
    for at in [ally,second]:g.word(g.pools[at]['body']+0xa0,bits(.1))
    before=list(g.effects)
    g.step(0x313435,6,stack=(source_slot,1234,0,2,item+0x268),eax=PLAYER,edi=item+0x268)
    assert g.effects==before
    for at in [ally,second]:close(g.float(g.pools[at]['body']+0xa0),.1)
    # Missing visual resources must not disable the gameplay skill.
    g.word(item+0x290,0)
    assert g.activate(item,2234)
    for at in [ally,second]:close(g.float(g.pools[at]['body']+0xa0),g.float(g.pools[at]['body']+0x9c))
    assert g.effects==before
    print('Medic: activation-only healing; visual reconstruction never heals; missing visuals do not disable healing: PASS')
    print('medical skills: ranks 0..3/0..2/0..4, out-of-range refused; duration start/tick/restore; healing-only activation; protection; limb health; regeneration; Adrenalin damage/heal; allied damage; Medic radius/team/life filters and references: PASS')

    return (
        tuple(tuple((name,g.read(pool+0xa0)) for name,pool in g.pools[at].items())
              for at in [PLAYER,ally,far,enemy,dead,second]),
        tuple(g.read(at+0x114)&255 for at in g.effects),
        tuple((g.read(e+0x14),g.read(e+0x18),g.read(e+0x1c)) for e in g.emitted),
    )

def check_combo(data,kit=0):
    # Numb Legs (sprint stamina), Take Cover (medicine healing crouched) and
    # Unflinching (bullets' slow through the real stagger, with Spring), ranks
    # 0..2, 0..2 and 0..4 in modifier 45 (Unflinching three bits at 4),
    # painkiller on/off, effective crouch vs the key.
    outcome=[]
    for combo in range(128):
        numb,cover,unflinching=combo&3,(combo>>2)&3,(combo>>4)&7
        valid=numb<=2 and cover<=2 and unflinching<=4
        if not valid and combo not in (3,12,5<<4,6<<4,7<<4,(5<<4)|10,127):continue
        for active in (False,True):
            for crouched in (False,True):
                for spring in (False,True):
                    g=MedicalGame(data)
                    g.emu.mem_write(PLAYER+0x115,bytes([kit]))
                    g.combo(combo)
                    bandage=g.healing(('body',),True,3)          # it is no painkiller
                    pain=g.carried(True,active)
                    g.crouch(crouched)
                    g.emu.mem_write(PLAYER+0x330,struct.pack('<I',0x100 if not crouched else 0))  # the key alone is no crouch
                    r=lambda x:x if valid else 0
                    sprint=g.sprint(10)
                    close(sprint,10*(1-.2*r(numb)) if active else 10)
                    for at,value in ((0x29c,5000),(0x2a0,bits(1)),(0x2a8,2000)):g.word(bandage+at,value)
                    body=g.pools[PLAYER]['body'];g.word(body+0xa0,bits(.25));g.tick_drug(bandage,1000)
                    healed=g.float(body+0xa0)-.25
                    close(healed,.5*(1+.1*r(cover)) if crouched else .5)
                    s=g.spring(SPRING);g.call(PASSIVE_LINK,eax=s)
                    if spring:g.call(ACTIVE_LINK,eax=s)
                    recent=g.block(24)
                    g.emu.mem_write(recent,struct.pack('<IfIf',9900,.15,9800,.3))
                    g.word(PLAYER+0x2e8,recent);g.word(PLAYER+0x2ec,recent+16)
                    g.emu.mem_write(PLAYER+0x31c,struct.pack('<ff',.5,.5));g.word(PLAYER+0x2fc,MOVEMENT)
                    g.call(STAGGER,(10000,),eax=PLAYER)
                    slow=0 if spring else .45*((1-.1*r(unflinching)) if active else 1)
                    close(g.float(PLAYER+0x300),-slow)
                    outcome.append((combo,active,crouched,spring,sprint,healed,g.read(PLAYER+0x300)))
    print('Numb Legs, Take Cover, Unflinching: ranks 0..2/0..2/0..4, painkiller on/off, effective crouch, Spring on/off, ranks 3/3/5..7 refused: PASS')
    return outcome

def check_pressed_entry(data):
    # A press as a whole, the kinds' own actives in it: it must not bypass Medic.
    g=MedicalGame(data)
    g.ranks(1<<20)
    ally=g.player(1,0,(1,0,0))
    pool=g.pools[ally]['body']
    g.word(pool+0xa0,bits(.1))
    g.word(PLAYER+0x108,HOLDER_VT)
    g.word(DM,g.read(PLAYER+0x2e0))
    inventory=g.block(0x200);g.word(inventory+0x174,PLAYER+0x108)
    vt=LIFEBONE_VT
    items=[]
    for slot in [13,14]:
        item=g.block(0x500);items.append(item)
        for off,value in [(0,vt),(0x250,inventory),(0x24c,1),(0x280,3),(0x48c,3000)]:g.word(item+off,value)
        g.word(inventory+0x10c+slot*4,item)
    g.call(0x313300,(1,1234),ecx=items[0])
    close(g.float(pool+0xa0),g.float(pool+0x9c))
    for item in items:
        assert g.read(item+0x280)==4 and g.read(item+0x2a0)==1234
        assert g.read(item+0x494)==3000
    # Repeated press and key-up cannot heal again while both items are active.
    g.word(pool+0xa0,bits(.1))
    for pressed in [1,0]:
        g.call(0x313300,(pressed,2234),ecx=items[0])
        close(g.float(pool+0xa0),.1)
    # Pressing the active item still fires another ready artefact of its kind.
    g.word(items[1]+0x280,3)
    g.call(0x313300,(1,3234),ecx=items[0])
    # its second use: 80 % of the missing health (artefacts.md, "Wear from activation")
    close(g.float(pool+0xa0),.1+(g.float(pool+0x9c)-.1)*.8)
    assert g.read(items[0]+0x2a0)==1234 and g.read(items[1]+0x2a0)==3234
    assert g.read(ally+0xd0)==10
    print('Medic: real detoured action entry, multiple Larkspurs, key-up, active/ready mix and references: PASS')

# Concentration (patch 94): each reload state's get_weapon_lexeme from its
# entry to the store of apply_modifier's result, the real getter of modifier 13
# between: the sites (after the call) are inside. (entry, store, clip speed's offset)
RELOADS = [(0x30E1F0, 0x30E26A, 0x138), (0x30F5A0, 0x30F62D, 0x138),
           (0x30FE90, 0x30FF17, 0x138), (0x311070, 0x3110F0, 0x14C)]
RELOAD_BONUS = [0, .10, .15, .20]

def check_reload(data,kit=0):
    # The clip speed B (the state's), the kit's reload sum S (modifier 13),
    # Concentration's ranks 0..7 in three bits at 7 (4..7 refused: no skill at
    # all) beside Unflinching 4 (no longer exclusive), an antitoxin on/off (a
    # painkiller and a science medkit are none): B x max(0, 1 + S + bonus).
    outcome=[]
    for concentration in range(8):
        for antitoxin in (False,True):
            g=MedicalGame(data)
            g.emu.mem_write(PLAYER+0x115,bytes([kit]))
            g.combo((concentration<<7)|(4<<4))
            g.carried(True,True,3)                        # an active painkiller is no antitoxin
            g.healing(('infection','body'),True,4)        # nor the science medkit
            g.healing(('infection',),antitoxin)
            rank=concentration if concentration<=3 else 0
            weapon=g.block(0x600);g.word(weapon+8,PLAYER)
            for entry,store,speed in RELOADS:
                state=g.block(0x200);g.word(state+0x120,weapon);g.word(state+0x130,state+0x144)
                for s in (0,.12,-.5,-1.5):
                    g.ranks(s,13)
                    for base in (0,.8):
                        g.word(state+speed,bits(base))
                        clip=g.step(entry,store-entry,edi=state)
                        bonus=RELOAD_BONUS[rank] if antitoxin and 1+s>0 else 0
                        close(clip,base*(max(0,1+s)+bonus))
                        outcome.append((concentration,antitoxin,entry,s,base,clip))
    print('Concentration reload: modifier 13 +10/+15/+20% added to the kit\'s (0, +12%, -50%, -150%) at all four reload states, 0..3 (4..7 refused), beside Unflinching, an antitoxin on/off (a painkiller, a science medkit none), no clip speed none: PASS')
    return outcome

# Sharp Eye: weapon_core::instant_aim_start / _end from after their first call to
# just past the site (its replayed movss xmm2), the real getter of modifier 49 between.
AIMS = [(0x2E1B66, 0x2E1BA7), (0x2E1C07, 0x2E1C48)]
AIM_BONUS = [0, .12, .15, .18]

def check_aim(data,kit=0):
    # The sight's time B (weapon+5F8h), the kit's aim sum S (modifier 49),
    # Sharp Eye's ranks 0..3 in two bits at 12, an antitoxin on/off (a
    # painkiller none): B x max(0, 1 + S - bonus), up and down.
    outcome=[]
    for rank in range(4):
        for antitoxin in (False,True):
            g=MedicalGame(data)
            g.emu.mem_write(PLAYER+0x115,bytes([kit]))
            g.combo((rank<<12)|(3<<10)|(3<<7))
            g.carried(True,True,3)
            g.healing(('infection',),antitoxin)
            weapon=g.block(0x700);g.word(weapon+8,PLAYER)
            for entry,end in AIMS:
                for s in (0,-.12,-.9,-1.5):
                    g.ranks(s,49)
                    for base in (0,.4):
                        g.word(weapon+0x5f8,bits(base))
                        time=g.step(entry,end-entry,edi=weapon)
                        bonus=AIM_BONUS[rank] if antitoxin and 1+s>0 else 0
                        close(time,base*max(0,max(0,1+s)-bonus))
                        outcome.append((rank,antitoxin,entry,s,base,time))
    print('Sharp Eye: modifier 49 -12/-15/-18% added to the kit\'s (0, -12%, -90%, -150%) as the sight comes up and goes down, an antitoxin on/off (a painkiller none), never below 0: PASS')
    return outcome

# Second Wind: medkit::tick's first tick of the active time.
def check_second_wind(data,kit=0):
    # Ranks 0..3 in two bits at 10; the drug beginning an antitoxin, a science
    # medkit, a painkiller or a bandage; the stamina (player+6C0h: +0 its most,
    # +6Ch now) raised by 20/30/40, never past the most.
    outcome=[]
    for rank in range(4):
        for kind in ('antitoxin','science','painkiller','bandage'):
            for current in (10,80):
                g=MedicalGame(data)
                g.emu.mem_write(PLAYER+0x115,bytes([kit]))
                g.combo((rank<<10)|(3<<7));g.pool(PLAYER,'infection',1)
                item={'antitoxin':lambda:g.healing(('infection',),True),
                      'science':lambda:g.healing(('infection','body','head'),True),
                      'painkiller':lambda:g.carried(True,True),
                      'bandage':lambda:g.healing(('body',),True)}[kind]()
                g.word(PLAYER+0x6c0,bits(100));g.word(PLAYER+0x6c0+0x6c,bits(current))
                for at in (0x29c,0x2a8):g.word(item+at,15000)
                g.word(item+0x2a0,bits(1));g.tick_drug(item)
                assert g.works()==1
                energy=[0,20,30,40][rank] if kind=='antitoxin' else 0
                close(g.float(PLAYER+0x6c0+0x6c),min(100,current+energy))
                close(g.float(PLAYER+0x6c0),100)
                outcome.append((rank,kind,current,g.read(PLAYER+0x6c0+0x6c)))
    print('Second Wind: an antitoxin\'s active time begins: +20/+30/+40 energy up to the most; a science medkit, a painkiller, a bandage none: PASS')
    return outcome

# Fleet Foot: base_player::movement_speed whole, from its entry to the
# medical.movement site (0x2DBC91), its walked and aimed branches through the
# medical.speed site (0x2DBC84), and base_player::max_speed whole (its
# movement.cap site 0x2DC068), the real getter of modifier 4 in both.
MOVEMENT_SPEED, MOVEMENT_END, MAX_SPEED = 0x2DBB50, 0x2DBC91, 0x2DC010
SPEED_BONUS = [0, .03, .04, .05]
DESIRED = [0.5 + 0.05 * i for i in range(13)]       # the player's +15Ch: walk 0-5, crouch 6-11, sprint 12
MINIMAL = [ratio / 4 for ratio in DESIRED]          # +190h
# (direction, posture, mode, aimed, the state 0x2F0980 picks)
GAITS = [(6,0,1,0,0),(6,0,1,1,3),(18,0,1,0,1),(24,0,1,0,2),(6,1,1,0,6),(6,0,3,0,12)]
WALK, SPRINT = (3.5, .875), (5.0, 1.25)             # max_speed's walk_fwd and sprint_fwd (+1E8h..+1F4h)

def f32(value): return struct.unpack('<f',struct.pack('<f',value))[0]

def check_fleet_foot(data,kit=0):
    # Ranks 0..3 in two bits at 14 beside the column's others at their top; an
    # antitoxin on/off (an active painkiller and science medkit are none); the
    # kit's movement sum S4 (0, +15%, -10%, -150%): the clips' ratio v x (1 +
    # S4 + bonus) and the step's cap desired x (1 + S4 + bonus), each floored
    # by its minimal as the game's; S4 at -1 or below stops both as before.
    outcome=[]
    for rank in range(4):
        for antitoxin in (False,True):
            g=MedicalGame(data)
            g.emu.mem_write(PLAYER+0x115,bytes([kit]))
            g.combo((rank<<14)|(3<<12)|(3<<10)|(3<<7))
            g.carried(True,True,3)
            g.healing(('infection','body'),True,4)
            g.healing(('infection',),antitoxin)
            g.emu.mem_write(PLAYER+0x15c,struct.pack('<13f',*DESIRED))
            g.emu.mem_write(PLAYER+0x190,struct.pack('<13f',*MINIMAL))
            g.emu.mem_write(PLAYER+0x1e8,struct.pack('<4f',WALK[0],SPRINT[0],WALK[1],SPRINT[1]))
            g.word(PLAYER+0x128,0)                     # nothing in hands: max_speed's walk pick
            for s4 in (0,.15,-.1,-1.5):
                g.ranks(s4,4)
                factor=max(0,1+s4)
                bonus=SPEED_BONUS[rank] if antitoxin and factor>0 else 0
                for direction,posture,mode,aimed,state in GAITS:
                    esp=STACK-0x100
                    for i,v in enumerate((STOP,PLAYER,posture,mode,aimed)):g.word(esp+4*i,v)
                    g.emu.reg_write(UC_X86_REG_ESP,esp);g.emu.reg_write(UC_X86_REG_EAX,direction)
                    g.emu.emu_start(MOVEMENT_SPEED,MOVEMENT_END,count=2_000_000)
                    assert g.emu.reg_read(UC_X86_REG_EIP)==MOVEMENT_END
                    clip=struct.unpack('<f',(g.emu.reg_read(UC_X86_REG_XMM0)&0xffffffff).to_bytes(4,'little'))[0]
                    v,m=f32(DESIRED[state]),f32(MINIMAL[state])
                    close(clip,max(m,v*(factor+bonus)))
                    outcome.append((rank,antitoxin,s4,state,clip))
                g.call(MAX_SPEED,eax=PLAYER)
                cap=struct.unpack('<f',(g.emu.reg_read(UC_X86_REG_XMM0)&0xffffffff).to_bytes(4,'little'))[0]
                close(cap,max(WALK[1],WALK[0]*(factor+bonus)))
                assert g.emu.reg_read(UC_X86_REG_ESP)==STACK-0x100
                outcome.append((rank,antitoxin,s4,cap))
    # A drug's start and end: a
    # holder with Fleet Foot asks for a selection of its movement's clips
    # (+33Eh) for an antitoxin, not for a painkiller or a science medkit, and
    # one without it for none; the duration as before.
    for rank in range(4):
        for kind in ('antitoxin','science','painkiller'):
            for active in (True,False):
                g=MedicalGame(data)
                g.emu.mem_write(PLAYER+0x115,bytes([kit]))
                g.combo(rank<<14)
                item={'antitoxin':lambda:g.healing(('infection',),False),
                      'science':lambda:g.healing(('infection','body'),False),
                      'painkiller':lambda:g.carried(True,False)}[kind]()
                g.emu.mem_write(PLAYER+0x33e,b'\0')
                assert g.press(item,15000,1000)==(15000,1000)
                if not active:
                    g.emu.mem_write(PLAYER+0x33e,b'\0');g.stop(item)
                assert g.emu.mem_read(PLAYER+0x33e,1)==bytes([int(rank>0 and kind=='antitoxin')]),(rank,kind,active)
                outcome.append((rank,kind,active))
    print('Fleet Foot: movement +3/+4/+5% added to the kit\'s modifier 4 (0, +15%, -10%, -150%) in movement_speed (walk, aimed, sideways, back, crouch, sprint) and in max_speed\'s cap, the minimal floors kept, an antitoxin on/off (a painkiller, a science medkit none); an antitoxin turned on or off asks for a selection: PASS')
    return outcome

def check_regeneration(data,kit=0):
    # The kit's regeneration modifiers (10 seconds off the delay, 9 the limit
    # raised: the Regeneration booster's -2 and 1) at body_part::regenerate's
    # join 0x32A53F, then the whole native body_part::regenerate. Modifier 10
    # as the kit's own float, 9 as an item's node in its list (as a booster in
    # a pocket adds it), so both of the getter's sums are run.
    g=MedicalGame(data)
    g.emu.mem_write(PLAYER+0x115,bytes([kit]))
    container=KITS+0xf4+kit*0x704
    node=g.block(0x10)
    def booster(on):
        g.word(container+10*4,bits(-2 if on else 0))
        g.word(node+4,0);g.word(node+0xc,bits(1 if on else 0))
        g.word(container+0x110+9*0x14+4,node);g.emu.mem_write(container+0x120+9*0x14,b'\1')
    g.ranks(3<<6)
    g.step(0x2d706f,7,ebp=PLAYER)
    pools=g.pools[PLAYER]
    for on in [False,True]:
        booster(on)
        for name,rate,limit in [('body',.03,.5),('head',.03,.5),('left_leg',.03,.2),('pain',.1,1),('right_hand',0,0)]:
            pool=pools[name];delay=g.read(pool+0xac)
            assert delay==6500
            stack=[0]*12;stack[4]=bits(rate);stack[5]=delay;stack[6]=bits(limit);stack[9]=12345
            g.step(0x32a53f,6,stack=stack,eax=delay,edi=pool)
            regenerates=on and rate>0
            assert g.emu.reg_read(UC_X86_REG_EAX)==(4500 if regenerates else 6500),name
            close(g.float(STACK-0x100+0x18),1 if regenerates else limit)
            assert g.emu.reg_read(UC_X86_REG_EBP)==12345
    # The native regenerates the body from 10 %: to its 50 % without the
    # booster, to full with it; never before the delay.
    body=pools['body']
    for on,now,expected in [(False,3900,.1),(False,200000,.5),(True,1900,.1),(True,200000,1)]:
        booster(on)
        g.word(body+0xa0,bits(.1));g.word(body+0xa4,bits(.03));g.word(body+0xa8,bits(.5));g.word(body+0xb0,0)
        g.call(0x32a4b0,(now,now),edi=body)
        close(g.float(body+0xa0),expected)
        close(g.float(body+0xa8),.5)
    print('Regeneration booster: delay after Metabolism 3 -> 2 s less, limit 50 %/20 % -> 100 %, pools without regeneration and kits without it unchanged; native regenerate to full: PASS')

HIT_BY_TYPE = 0x329FF0         # body_part_parameters::hit_by_type (part, bullet, hit, &damage, &piercing), `ret 14h`
HIT_TAKEN, HIT_RETURN = 0x32A12F, 0x32A17C    # after all that takes from a hit; its epilogue (pop edi .. ret 14h)
PLAYER_HIT = 0x2D9AE0          # base_player::hit, thiscall (time, attacker, part, kind, damage, piercing, initiator, item)
CARRIER_TICK = 0x2DAAD3        # battery.carrier_tick: EBX the player, EDI now, EBP the tick's ms
TANK_REDUCE, DRUG_REDUCE = 0x33E6F0, 0x33DB30  # oxygen_tank::reduce_damage, medkit::reduce_damage
BIND = 0x33E960                # the protectors' delegate bind (the tank's ctor 0x33E1AD): EAX the delegate; (fn, 0, this, 0)
PROTECTOR_VT = 0xA11274
QUERY_RESOURCES = 0xE5B60      # vostok::resources::query_resources (cdecl)

def overdosing(g):
    """The painkiller's relief and the Black Market Medkit's at once in the player's pockets: 6 s
    into the painkiller's (pressed 1 s, 5 s of its 10 left) and the medkit's (4 s of its 10 left):
    a tick of 50 ms takes 0.2 x 0.05."""
    def drug(slot,tree,remaining,duration):
        item=g.carried(True,True,slot)
        config=g.block(0x400);g.emu.mem_write(config,config_bytes({'data':tree},config))
        entry=g.block(0x200);holder=g.block(0x200)
        g.word(item+0x25c,entry);g.word(entry+0x114,holder);g.word(holder+0x108,config)
        g.word(item+0x29c,duration);g.word(item+0x2a0,bits(1));g.word(item+0x2a4,1000)
        g.word(item+0x2a8,remaining);g.word(item+0x2ac,0)
        return item
    return drug(5,{'srp_overdose':{'toxic_per_sec':.2}},5000,10000),drug(6,{'srp_painkiller_sec':10.},4000,13000)

def check_overdose_unreduced(data):
    # The overdose (patch 94's battery.carrier_tick, the painkiller's relief and
    # the Black Market Medkit's at once) through the real overdose_tick, its hit
    # taken by the game's own hit_by_type on one part. base_player::hit is a
    # stub that hands its damage and piercing to hit_by_type (as hit_body_part
    # 0x2E50D4 does), the rest of hit_by_type (the health, the routes) is cut
    # at 0x32A12F, where all that takes from a hit is done. The protectors are
    # the game's: a worn oxygen tank's (face, toxic, threshold over the dose:
    # it blocks all of it), an antitoxin's (infection, toxic, x0.5); the kit's
    # modifier 8 at -0.5 (anomaly_damage). Each takes from a toxic hit as ever,
    # nothing from the dose.
    g=MedicalGame(data)
    model=g.read(PLAYER+0x2e0);g.word(model+0x3b8,model)   # the model's owner: model+3B0h the player
    def part(name):
        pool=g.block(0x400);text=g.block(16);g.emu.mem_write(text,name.encode()+b'\0')
        g.word(pool+0x80,text);g.word(pool+0x7c,model)
        for off in [0x9c,0xa0,0xb4]:g.word(pool+off,bits(1))
        armour=g.block(0x20);g.word(armour+4,4);g.word(pool+0x18,armour)   # toxic: no armour
        last=g.read(model+0x110)
        while g.read(last):last=g.read(last)
        g.word(last,pool)
        return pool
    face,infection=part('face'),part('infection')
    def protector(pool,name,kind,coefficient,threshold,owner,reduce):
        node=g.block(0x90);g.word(node,PROTECTOR_VT)
        g.emu.mem_write(node+0x70,name.encode()+b'\0');g.word(node+0x80,kind)
        g.word(node+0x84,bits(coefficient));g.word(node+0x88,bits(threshold))
        g.call(BIND,(reduce,0,owner,0),eax=node+8)
        g.word(pool+0xbc,g.read(pool+0xbc)+1);g.word(pool+0xc4,node);g.word(pool+0xc8,node)
        return node
    tank=g.block(0x300)
    g.word(tank+0x28c,protector(face,'face',4,.01,.3,tank,TANK_REDUCE));g.emu.mem_write(tank+0x290,b'\1')
    antitoxin=g.healing(('infection',),True)
    g.word(antitoxin+0x294,protector(infection,'infection',4,.5,0,antitoxin,DRUG_REDUCE))
    g.emu.mem_write(antitoxin+0x298,b'\1')
    overdosing(g)
    hit=g.block(0x50);g.word(hit+0x1c,4);g.word(hit+0x3c,42000)
    pierce=g.block(4);dose=g.block(8)
    stub=g.block(0x40)
    def hand_over(pool):
        # mov eax,[esp+14h] / mov [dose],eax / lea eax,[esp+18h] / push eax / lea eax,[esp+18h] / push eax
        # push hit / push -1 / push pool / call hit_by_type / mov eax,[esp+14h] / mov [dose+4],eax / ret 20h
        code=b'\x8b\x44\x24\x14\xa3'+struct.pack('<I',dose)+b'\x8d\x44\x24\x18\x50\x8d\x44\x24\x18\x50'
        code+=b'\x68'+struct.pack('<I',hit)+b'\x6a\xff\x68'+struct.pack('<I',pool)
        call=stub+len(code);code+=b'\xe8'+struct.pack('<i',HIT_BY_TYPE-(call+5))
        code+=b'\x8b\x44\x24\x14\xa3'+struct.pack('<I',dose+4)+b'\xc2\x20\x00'
        g.emu.mem_write(stub,code)
    g.emu.mem_write(PLAYER_HIT,b'\xe9'+struct.pack('<i',stub-(PLAYER_HIT+5)))
    def taken(emu,address,size,_):emu.reg_write(UC_X86_REG_EIP,HIT_RETURN)
    g.emu.hook_add(UC_HOOK_CODE,taken,begin=HIT_TAKEN,end=HIT_TAKEN)
    # The tick's other hooks: Forest Protection's glow asks for its effects
    # (query_resources, cdecl), never answered here.
    def unanswered(emu,address,size,_):
        esp=emu.reg_read(UC_X86_REG_ESP);emu.reg_write(UC_X86_REG_EIP,g.read(esp));emu.reg_write(UC_X86_REG_ESP,esp+4)
    g.emu.hook_add(UC_HOOK_CODE,unanswered,begin=QUERY_RESOURCES,end=QUERY_RESOURCES)
    def toxic(pool,name,amount):
        text=g.block(16);g.emu.mem_write(text,name.encode()+b'\0');g.word(hit,text)
        damage=g.block(4);g.word(damage,bits(amount));g.word(pierce,bits(1000))
        g.call(HIT_BY_TYPE,(pool,0xffffffff,hit,damage,pierce))
        return g.float(damage)
    def overdose(pool,name):
        text=g.block(16);g.emu.mem_write(text,name.encode()+b'\0');g.word(hit,text)
        hand_over(pool);g.word(dose,0);g.word(dose+4,0)
        g.step(CARRIER_TICK,5,ebx=PLAYER,edi=42000,ebp=50)
        return g.float(dose),g.float(dose+4)
    for case,pool,name,before in [('a worn oxygen tank',face,'face',0),('an antitoxin',infection,'infection',.005)]:
        close(toxic(pool,name,.01),before)
        given,taken_=overdose(pool,name)
        close(given,.01);close(taken_,.01)
        print(f'Overdose with {case} on: a toxic hit of 0.01 leaves {before}, the dose 0.01 whole: PASS')
    neither=part('face')
    g.word(KITS+0xf4+8*4,bits(-.5))
    close(toxic(neither,'face',.01),.005)
    given,taken_=overdose(neither,'face')
    close(given,.01);close(taken_,.01)
    print('Overdose with neither (modifier 8 at -0.5): a toxic hit of 0.01 leaves 0.005, the dose 0.01 whole: PASS')

LAST_PASS = 0x1B3378           # postprocess.last_pass: the last pass's choice, ESP stage_postprocess::execute's frame
ABERRATION_CONSTANT = 0x1B3451 # postprocess.aberration_constant: aberration_parameters at ESP+0D8h, w at +0E4h
QPC_SLOT, QPF_SLOT = 0x870158, 0x870150

def check_overdose_view(data):
    # The overdose's picture (patch 94): the viewed player's overlap at his tick, the hud's frame
    # (update_player_icons' start) beating, then the render thread's last pass: its aberration
    # turned on (with the environment's amounts 0) or left on, aberration_parameters.w carrying
    # 1 + the level's thousandths + the pulse; nothing of it without an overlap, and none once it
    # ends. The machine's clock is a word of ours (QueryPerformanceCounter, 1000 a second);
    # base_player::hit returns at once (the dose is check_overdose_unreduced's).
    g=MedicalGame(data)
    clock=g.block(4);stubs=g.block(0x80)
    # mov eax,[esp+4] / mov ecx,[clock] / mov [eax],ecx / mov dword [eax+4],0 / mov eax,1 / ret 4
    g.emu.mem_write(stubs,b'\x8b\x44\x24\x04\x8b\x0d'+struct.pack('<I',clock)+b'\x89\x08\xc7\x40\x04\x00\x00\x00\x00\xb8\x01\x00\x00\x00\xc2\x04\x00')
    g.emu.mem_write(stubs+0x40,b'\x8b\x44\x24\x04\xc7\x00\xe8\x03\x00\x00\xc7\x40\x04\x00\x00\x00\x00\xb8\x01\x00\x00\x00\xc2\x04\x00')
    g.word(QPC_SLOT,stubs);g.word(QPF_SLOT,stubs+0x40)
    g.emu.mem_write(PLAYER_HIT,b'\xc2\x20\x00')
    def unanswered(emu,address,size,_):
        esp=emu.reg_read(UC_X86_REG_ESP);emu.reg_write(UC_X86_REG_EIP,g.read(esp));emu.reg_write(UC_X86_REG_ESP,esp+4)
    g.emu.hook_add(UC_HOOK_CODE,unanswered,begin=QUERY_RESOURCES,end=QUERY_RESOURCES)
    ui=g.block(0x400);g.emu.mem_write(ui+0x24,b'\0')   # the hud shows place 0, the player's
    frame=g.block(0x400)
    # The hud frame's handler alone (the site's other handlers, Artifact Hunt's and the rest, are
    # their checks'): the site's entry as hook_entries_026g.asm makes it, calling patch 94's
    # handler instead of the site's chain, then back.
    handler=base.arena().symbols['hook_medical_skills_on_overdose_view']
    entry=g.block(0x80)
    code=(b'\x8d\x64\x24\xfc\x9c\x60\xfc\x89\xe5\x81\xec\x00\x02\x00\x00\x83\xe4\xf0\x0f\xae\x04\x24'
          b'\x89\xe7\x83\xec\x08\x83\xe4\xf0\x89\x2c\x24\x89\x7c\x24\x04\x89\xe0\x83\xec\x0c\x50')
    code+=b'\xe8'+struct.pack('<i',handler-(entry+len(code)+5))
    code+=b'\x0f\xae\x0f\x89\xec\x61\x9d\x8d\x64\x24\x04'
    g.emu.mem_write(entry,code)
    def hud(now):
        g.word(clock,now);g.step(entry,len(code),stack=(STOP,ui))
    def last_pass(on,x=.3,y=.2):
        g.emu.mem_write(frame+0x13,bytes([on]));g.step(LAST_PASS,5,esp=frame)
        chosen=g.emu.mem_read(frame+0x13,1)[0]
        g.word(frame+0xd8,bits(x));g.word(frame+0xdc,bits(y));g.word(frame+0xe4,bits(7))
        g.step(ABERRATION_CONSTANT,9,esp=frame)
        return chosen,round(g.float(frame+0xd8),4),round(g.float(frame+0xdc),4),g.float(frame+0xe4)
    # no overlap: the pass as the game chose it, w its 0
    g.step(CARRIER_TICK,5,ebx=PLAYER,edi=42000,ebp=50)
    hud(1000)
    assert last_pass(0)==(0,.3,.2,0.0),last_pass(0)
    assert last_pass(1)==(1,.3,.2,0.0)
    # the overlap: a beat at once, its level 6 s in (past the full 5 s: 1)
    overdosing(g)
    g.step(CARRIER_TICK,5,ebx=PLAYER,edi=42050,ebp=50)
    hud(2000)
    chosen,x,y,w=last_pass(0)
    assert (chosen,x,y)==(1,0.0,0.0),(chosen,x,y)
    assert int(w-1)==1000 and w-int(w)>0.99,w
    print(f'Overdose picture: the last pass turned on, the environment\'s aberration 0, w {w:.3f} at the beat: PASS')
    chosen,x,y,w=last_pass(1)
    assert (chosen,x,y)==(1,.3,.2) and int(w-1)==1000,(chosen,x,y,w)
    # the pulse falls between beats (100 ms, 400 ms after it: the second thump past)
    g.word(clock,2100);w100=last_pass(0)[3];g.word(clock,2400);w400=last_pass(0)[3]
    assert 1.0<w100-int(w100)+1<2 and w400-int(w400)<w100-int(w100),(w100,w400)
    print(f'Overdose picture: the pulse {w100-int(w100):.3f} 100 ms after the beat, {w400-int(w400):.3f} at 400 ms: PASS')
    # the overlap over (the medkit's relief ended): the pass as the game chose it
    for item in g.read(PLAYER+0x10c)+0x10c+6*4,:
        g.word(g.read(item)+0x2a8,0)
    g.step(CARRIER_TICK,5,ebx=PLAYER,edi=42100,ebp=50)
    hud(2500)
    assert last_pass(0)==(0,.3,.2,0.0),last_pass(0)
    print('Overdose picture: none without the overlap, none the frame it ends: PASS')

def main():
    original=open(sys.argv[1],'rb').read()
    patched,_=base.build(original,'section',open(base.default_bin('section'),'rb').read(),None,open(base.late_join_bin(),'rb').read())
    check_overdose_unreduced(patched)
    check_overdose_view(patched)
    check_pressed_entry(patched)
    assert check_reload(patched)==check_reload(patched,2)
    assert check_second_wind(patched)==check_second_wind(patched,2)
    assert check_aim(patched)==check_aim(patched,2)
    assert check_fleet_foot(patched)==check_fleet_foot(patched,2)
    check_particle_capacity(patched)
    check_regeneration(patched);check_regeneration(patched,2)
    assert check_combo(patched)==check_combo(patched,2)
    assert run(patched)==run(patched,0x4000,2)==run(patched,0x8000,1)
    print("Medical simulation outcome identical across independent client memory layouts and all three kits: PASS")

if __name__=='__main__':main()
