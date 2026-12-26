package player_icons_fla
{
   import adobe.utils.*;
   import flash.accessibility.*;
   import flash.desktop.*;
   import flash.display.*;
   import flash.errors.*;
   import flash.events.*;
   import flash.external.*;
   import flash.filters.*;
   import flash.geom.*;
   import flash.globalization.*;
   import flash.media.*;
   import flash.net.*;
   import flash.net.drm.*;
   import flash.printing.*;
   import flash.profiler.*;
   import flash.sampler.*;
   import flash.sensors.*;
   import flash.system.*;
   import flash.text.*;
   import flash.text.engine.*;
   import flash.text.ime.*;
   import flash.ui.*;
   import flash.utils.*;
   import flash.xml.*;
   import scaleform.gfx.Extensions;
   import survarium.controls.HUDIconLayer;
   import survarium.controls.HUDMarker;
   
   public dynamic class MainTimeline extends MovieClip
   {
      
      public var iconControl:HUDIconLayer;
      
      public var movingLeft:Boolean;
      
      public var lastPosY:Number;

      // force_interface_hidden's state, for the layer frame 1 makes.
      public var objectsForced:Boolean = false;

      // srp_show_enemies' state, for the layer frame 1 makes.
      public var enemiesShown:Boolean = false;

      // srp_show_carriers' state, for the layer frame 1 makes.
      public var carriersShown:Boolean = false;

      // The interface's own state (the key, a match that forces it), and whether a short scene has the screen:
      // the markers show only while both let them.
      private var _interfaceShown:Boolean = true;

      private var _matchAway:Boolean = false;
      
      public function MainTimeline()
      {
         super();
         addFrameScript(0,this.frame1);
      }
      
      // The key that hides the interface (exe patch 62, F11; docs/notes/hide-ui-key.md): the markers
      // and names over heads are this movie's root, hidden in one step with the hud; the movie runs on.
      public function hide_interface(hidden:Boolean) : void
      {
         // forced (Blackout, force_interface_hidden) the key does nothing: the players' markers stay
         if(this.objectsForced)
         {
            return;
         }
         this.showInterface(!hidden);
      }

      // A mission's short scene (exe patch 616): no marker and no name shows while its players are held.
      public function mission_scene(on:Number, black:Number) : void
      {
         this._matchAway = on != 0;
         this.showInterface(this._interfaceShown);
      }

      private function showInterface(shown:Boolean) : void
      {
         this._interfaceShown = shown;
         visible = shown && !this._matchAway;
      }

      // The interface forced hidden for a match (exe patch 62's hide_ui_force, Blackout; docs/notes/blackout.md):
      // the match's objects' markers (HUDIconLayer.FIRST_OBJECT on: the batteries and the like) hidden, the
      // players' markers shown as in a plain match (the teammates'; an enemy's never, HUDIconLayer.canShow).
      // In Faction Wars hide the root too, including names, carriers and late marker updates.
      public function force_interface_hidden(forced:Boolean, factionWars:Boolean = false) : void
      {
         if(forced || this.objectsForced)
         {
            this.showInterface(!factionWars);
         }
         this.objectsForced = forced;
         this.applyForced();
      }

      // The enemies' markers and names shown too: a replay (exe patch 135, told right after the game's
      // set_enemy_icon_ids at each match's start, before any marker; docs/notes/replay-map.md). False a live
      // match: an enemy's marker never shows. Kept for frame 1's layer when told before it.
      public function srp_show_enemies(shown:Boolean) : void
      {
         this.enemiesShown = shown;
         this.applyForced();
      }

      // Artifact Hunt (its exe patch, told with the enemy list at each match's start; false another
      // mode; docs/notes/artefact_hunt.md "The carrier"): the carrier's mark (the game's,
      // modifier_visible) the artefact's instead of the battery's box. An enemy carrier's marker never
      // shows (the minimaps alone show him to the other team). Kept for frame 1's layer when told before it.
      public function srp_show_carriers(shown:Boolean) : void
      {
         this.carriersShown = shown;
         this.applyForced();
      }

      private function applyForced() : void
      {
         if(this.iconControl)
         {
            this.iconControl.enemiesShown = this.enemiesShown;
            this.iconControl.objectsHidden = this.objectsForced;
            this.iconControl.carriersShown = this.carriersShown;
         }
      }

      public function freeze_tag_markers(mask:uint) : void
      {
         this.iconControl.freezeMarkers(mask);
      }

      public function create_player_icon(id:uint, kind:uint = 0, baseScale:Number = 1) : void
      {
         this.iconControl.create_player_icon(id,kind,baseScale);
      }
      
      public function set_player_icon_name(id:uint, str:String) : void
      {
         this.iconControl.set_player_icon_name(id,str);
      }
      
      public function mission_man(place:uint, team:uint, name:String) : void
      {
         this.iconControl.mission_man(place,team,name);
      }
      
      public function set_player_icon_type(id:uint, type:uint) : void
      {
         this.iconControl.set_player_icon_type(id,type);
      }
      
      public function set_player_icon_container(id:uint, container:Boolean) : void
      {
         this.iconControl.set_player_icon_container(id,container);
      }
      
      public function set_player_icon_label(id:uint, label:String) : void
      {
         this.iconControl.set_player_icon_label(id,label);
      }
      
      public function set_enemy_icon_ids(value:Array) : void
      {
         // Told at each match's start: a match that closed during a scene left the markers away.
         this._matchAway = false;
         this.showInterface(this._interfaceShown);
         this.iconControl.set_enemy_icon_ids(value);
      }
      
      public function set_player_icon_team(id:uint, team:uint) : void
      {
         this.iconControl.set_player_icon_team(id,team);
      }
      
      public function set_player_team(team:*) : void
      {
         this.iconControl.set_player_team(team);
      }
      
      public function set_player_icons_props(value:Array) : void
      {
         trace("set_player_icons_props",value.length);
         var icons:uint = value.length;
         for(var i:uint = 0; i < icons; i++)
         {
            this.iconControl.set_player_icon_props(value[i]);
         }
         trace("propsSetted");
      }
      
      public function mission_pin(... values) : void
      {
         this.iconControl.mission_pin(values);
      }

      public function mission_pin_label(slot:String, label:String) : void
      {
         this.iconControl.mission_pin_label(uint(slot),label);
      }

      public function mission_pin_unit(unit:String) : void
      {
         this.iconControl.missionUnit = unit;
      }

      public function mission_friends(named:uint, neutrals:uint, behind:uint, near:uint, waits:int = -1) : void
      {
         this.iconControl.mission_friends(named,neutrals,behind,near,waits);
      }

      public function mission_keep_clear(... values) : void
      {
         this.iconControl.mission_keep_clear(values);
      }

      public function mission_mate(place:uint, ms:int) : void
      {
         this.iconControl.mission_mate(place,ms);
      }

      public function mission_seconds_unit(word:String) : void
      {
         this.iconControl.missionSecondsUnit = word;
      }

      public function research_markers(... values) : void
      {
         this.iconControl.research_markers(values);
      }

      public function set_player_icon_pos(id:uint, posX:Number, posY:Number, scale:Number) : void
      {
         this.iconControl.set_player_icon_pos(id,posX,posY,scale);
      }
      
      public function set_player_icon_rotation(id:uint, rot:Number) : void
      {
         this.iconControl.set_player_icon_rotation(id,rot);
      }
      
      public function set_player_icon_visible(id:uint, bool:Boolean) : void
      {
         this.iconControl.set_player_icon_visible(id,bool);
      }
      
      public function set_player_name_visible(id:uint, bool:Boolean) : void
      {
         this.iconControl.set_player_name_visible(id,bool);
      }
      
      public function set_player_icon_glow(id:uint, bool:Boolean) : void
      {
         this.iconControl.set_player_icon_glow(id,true);
      }
      
      public function set_player_color(id:uint, red:uint, green:uint, blue:uint, alpha:uint = 255) : void
      {
         if(red == 255 && green == 0 && blue == 0)
         {
            this.set_player_icon_glow(id,true);
         }
         this.iconControl.set_player_color(id,red,green,blue,alpha);
      }
      
      public function set_player_icon_alpha(id:uint, alpha:uint) : *
      {
         this.iconControl.set_player_icon_alpha(id,alpha);
      }
      
      public function set_player_time_interval(value:uint) : void
      {
         this.iconControl.set_player_time_interval(value);
      }
      
      public function getRandomData(id:uint, name:String, x:int, y:int) : Object
      {
         return {
            id:id,
            name:name,
            x:x + Math.random() * 99,
            y:y + Math.random() * 99,
            z:0.2,
            visible:true,
            modifier_visible:false,
            name_visible:true,
            rgb:13434879,
            a:100
         };
      }
      
      public function updateProps() : void
      {
         var arr:Array = [];
         arr.push(this.getRandomData(1,"name_01",10,10));
         this.set_player_icons_props(arr);
      }
      
      public function onStageClick(e:Event) : void
      {
         this.updateProps();
      }
      
      internal function frame1() : *
      {
         iconControl = new HUDIconLayer();
         this.iconControl.register_icon_renderer(0,PlayerNameRenderer);
         this.iconControl.register_icon_renderer(1,MarkerRenderer);
         HUDMarker.setLabelRendererClass(MarkerLabel);
         this.applyForced();
         addChildAt(this.iconControl,0);
         movingLeft = false;
         lastPosY = 0;
         if(Extensions.isGFxPlayer)
         {
            this.create_player_icon(2,0,0.5);
            this.create_player_icon(1,1,1);
            this.create_player_icon(3,1,1);
            this.set_player_icon_pos(2,125,125,2);
            this.set_player_icon_pos(3,125,225,2);
            this.set_player_icon_pos(1,50,125,1);
            this.set_player_icon_visible(1,true);
            this.set_player_icon_visible(3,true);
            this.set_player_icon_type(1,0);
            this.set_player_icon_type(3,0);
            this.set_player_color(1,255,0,0,255);
            this.set_player_icon_visible(2,true);
            this.set_player_icon_type(2,0);
            this.set_player_color(2,255,0,0,255);
            stage.addEventListener(MouseEvent.CLICK,this.onStageClick);
         }
      }
   }
}

