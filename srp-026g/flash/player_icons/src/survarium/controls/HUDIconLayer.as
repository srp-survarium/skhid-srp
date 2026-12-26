package survarium.controls
{
   import flash.display.MovieClip;
   import flash.display.Sprite;
   import flash.events.Event;
   import flash.utils.getTimer;
   import flash.filters.DropShadowFilter;
   import flash.geom.ColorTransform;
   import flash.text.TextField;
   import flash.text.TextFieldAutoSize;
   import flash.utils.Dictionary;
   import flash.utils.getDefinitionByName;
   
   public class HUDIconLayer extends MovieClip
   {
      
      protected static const to_dir:Number = 180 / Math.PI;

      // The game's icon ids: 0 to 36 its players' (player::initialize_player_icon 0x1F29D0, the player's
      // index), from 37 the match's objects' (game_world_ui::initialize_match 0x2357A9.., update_player_icons
      // 0x23AA83: the batteries and the like).
      public static const FIRST_OBJECT:uint = 37;

      // An enemy's colour, the game's own for an enemy's name over his head (render_name 0x1F300F).
      public static const ENEMY_RGB:uint = 0xFF0000;
      // TeamSide.ENEMY of the hud's movie.
      private static const ENEMY_SIDE:uint = 2;

      // The match's objects' icons hidden (the interface forced hidden: MainTimeline.force_interface_hidden).
      protected var _objectsHidden:Boolean = false;
      
      protected var _markers:Dictionary = new Dictionary();

      // The markers by id, as _markers: the exe (patch 321) sets a frame's moves (x, y, scaleX,
      // scaleY, alpha) on them itself, as set_player_icon_props would, and sends the other changes
      // through it (docs/notes/hud-icons-on-change.md).
      public var markersById:Array = [];
      // Freeze Tag (patch 160): the places frozen, a bit each; their names and arrows are drawn ice blue
      // (HUDMarker.frozen), a marker made later included.
      private var _freezeMask:uint = 0;
      // The fallen mates' seconds left, by place, and the word for seconds.
      private var _fallen:Object = {};
      private var _secondsUnit:String = "";
      // The mission's named friends, a bit for each place, and the place of the one who waits, -1 nobody.
      private var _named:uint = 0;
      private var _neutral:uint = 0;
      private var _waits:int = -1;
      private var _behind:uint = 0;
      private var _near:uint = 0;

      public function freezeMarkers(mask:uint) : void
      {
         var changed:uint = _freezeMask ^ mask;
         _freezeMask = mask;
         for(var place:uint = 0; place < 20; place++)
         {
            if(this._markers[place] && (changed & (1 << place)))
            {
               this._markers[place].frozen = (mask & (1 << place)) != 0;
            }
         }
      }

      
      protected var _timeInterval:uint = 500;
      
      protected var _class:Dictionary = new Dictionary();
      
      protected var _enemyIds:Array = [];
      // The places of a mission's men (mission_man), a bit each: their markers carry the arrow.
      private var _missionMen:uint = 0;

      // The enemies' player icons shown too: a replay (exe patch 135, MainTimeline.srp_show_enemies;
      // docs/notes/replay-map.md). The enemy list is then not consulted.
      public var enemiesShown:Boolean = false;

      // Artifact Hunt (MainTimeline.srp_show_carriers, docs/notes/artefact_hunt.md): a carrier's mark
      // (the game's, HUDMarker.carrying) is the artefact's, not the battery's box. Only on a marker that
      // shows anyway: an enemy carrier's never does (the owner: the minimaps alone show him).
      protected var _carriersShown:Boolean = false;
      
      protected var _playerTeam:uint = 0;
      
      // Research's units on the screen (research_markers).
      protected var _research:Array = [];

      // Research's units and a mission's goal. Aim visibility belongs to the world markers' parent. Individual
      // swords pulses can never undo this fade or affect the top HUD.
      protected var _researchLayer:Sprite;
      protected var _researchTarget:Number = 1;
      protected var _researchFade:Object = null;

      // A mission's pins (mission_pin) by their slot: the goal's in slot 0, drawn over those beside it.
      protected var _missionMarkers:Array = [];
      private var _arrangement:MissionArrangement;

      public function HUDIconLayer()
      {
         super();
         this._researchLayer = new Sprite();
         this._researchLayer.mouseEnabled = false;
         this._researchLayer.mouseChildren = false;
         addChildAt(this._researchLayer,0);
         for(var slot:int = MissionMarker.SLOTS - 1; slot >= 0; slot--)
         {
            this._missionMarkers[slot] = new MissionMarker(slot == 0);
            this._researchLayer.addChild(this._missionMarkers[slot]);
         }
         this._arrangement = new MissionArrangement(this,this._researchLayer,this._missionMarkers,this._markers);
      }
      
      public function set objectsHidden(hidden:Boolean) : void
      {
         var id:*;
         _objectsHidden = hidden;
         this._researchLayer.visible = !hidden;
         if(hidden)
         {
            for(id in this._markers)
            {
               if(uint(id) >= FIRST_OBJECT)
               {
                  this._markers[id].visible = false;
               }
            }
         }
      }

      // Whether the icon of this id may show: an enemy's player icon never (the game's own rule) but in a
      // replay, an Artifact Hunt carrier's included; an object's not while the objects are hidden.
      protected function canShow(id:uint, renderer:HUDMarker) : Boolean
      {
         if(_objectsHidden && id >= FIRST_OBJECT)
         {
            return false;
         }
         return renderer.kind != 0 || this.enemiesShown || !this.isEnemy(id);
      }

      // A player of the other team (the game's enemy list, set_enemy_icon_ids). A mission's neutral is on one, and is
      // nobody's enemy.
      protected function isEnemy(id:uint) : Boolean
      {
         return this._enemyIds.indexOf(id) != -1 && !this.isNeutral(id);
      }

      private function isNeutral(place:uint) : Boolean
      {
         return place < 20 && (this._neutral & (1 << place)) != 0;
      }

      public function get carriersShown() : Boolean
      {
         return this._carriersShown;
      }

      public function set carriersShown(value:Boolean) : void
      {
         this._carriersShown = value;
         for(var id:* in this._markers)
         {
            HUDMarker(this._markers[id]).artefactCarry = value;
         }
      }

      // Research (mode 5), at a change and every 60 frames (research_arena
      // markers): the game's own team, the number of units, then ten numbers a
      // unit: cp_id, whether it is on the screen (off it or behind the camera:
      // hidden, as 0.27d), x, y in pixels, its distance from the camera in
      // metres, owner, the team taking it, its capture 0..100, the ms left of
      // its capture or neutralisation (0 none), whether the game's own player
      // is inside; then a number a unit: whether both teams are inside;
      // then whether the viewed player is aiming down sights, and the sole
      // occupying team for each unit (2 nobody/both). This differs from the
      // progress team during neutralisation. Older senders omit either tail:
      // no aim fade or enemy warning is inferred from incomplete information.
      public function research_markers(values:Array) : void
      {
         var ownTeam:uint = uint(values[0]);
         var count:uint = uint(values[1]);
         var aimAt:uint = 2 + 11 * count;
         this.setResearchAiming(count > 0 && aimAt < values.length && uint(values[aimAt]) != 0);
         var i:uint = 0;
         var at:uint;
         var contested:uint;
         var advancingAt:uint;
         var marker:ResearchMarker;
         while(this._research.length < count)
         {
            marker = new ResearchMarker();
            marker.visible = false;
            this._researchLayer.addChild(marker);
            this._research.push(marker);
         }
         while(i < this._research.length)
         {
            marker = this._research[i];
            at = 2 + 10 * i;
            contested = 2 + 10 * count + i;
            if(i >= count || at + 9 >= values.length || uint(values[at + 1]) == 0)
            {
               marker.hide();
            }
            else
            {
               advancingAt = aimAt + 1 + i;
               marker.update(uint(values[at]),uint(values[at + 5]),uint(values[at + 6]),Number(values[at + 7]),Number(values[at + 8]),uint(values[at + 9]) != 0,ownTeam,Number(values[at + 4]),contested < values.length && uint(values[contested]) != 0,advancingAt < values.length ? uint(values[advancingAt]) : ResearchMarker.NO_TEAM);
               marker.place(Number(values[at + 2]),Number(values[at + 3]) - ResearchMarker.LIFT);
            }
            i++;
         }
      }

      // One of a mission's pins in the world, told by the game at each change: its slot, then its place on the
      // screen in pixels, its distance in metres and whether the player aims (the pins fade then, as
      // Research's markers); the slot alone while there is none or it is not on the screen.
      public function mission_pin(values:Array) : void
      {
         var marker:MissionMarker = this._missionMarkers[values[0]];
         if(values.length == 1)
         {
            marker.hide();
         }
         else
         {
            marker.show(values[1],values[2],values[3]);
            this.setResearchAiming(values[4] != 0);
            this._arrangement.start();
         }
      }

      public function mission_pin_label(slot:uint, label:String) : void
      {
         MissionMarker(this._missionMarkers[slot]).label = label;
      }

      public function set missionUnit(value:String) : void
      {
         for each(var marker:MissionMarker in this._missionMarkers)
         {
            marker.unit = value;
         }
      }

      // Where the hud has words on the screen (MissionArrangement.keepClear).
      public function mission_keep_clear(values:Array) : void
      {
         this._arrangement.keepClear(values);
      }

      // A mate of the squad at `place` lies with `ms` left, below 0 he does not: told on a change, maybe before his
      // icon is made.
      public function mission_mate(place:uint, ms:int) : void
      {
         if(ms < 0)
         {
            delete this._fallen[place];
         }
         else
         {
            this._fallen[place] = Math.ceil(ms / 1000);
            this._arrangement.start();
         }
         if(this._markers[place])
         {
            this.showFallen(place,this._markers[place]);
         }
      }

      public function set missionSecondsUnit(value:String) : void
      {
         this._secondsUnit = value;
      }

      // The mission's named friends, its named neutrals and the friend who waits: told on a change, maybe before
      // their icons are made.
      public function mission_friends(named:uint, neutrals:uint, behind:uint, near:uint, waits:int) : void
      {
         this._named = named;
         this._neutral = neutrals;
         this._waits = waits;
         this._behind = behind;
         this._near = near;
         if(named != 0 || neutrals != 0)
         {
            this._arrangement.start();
         }
         for(var place:uint = 0; place < 20; place++)
         {
            if(this._markers[place])
            {
               this.showFriend(place,this._markers[place]);
            }
         }
      }

      private function showFriend(place:uint, marker:HUDMarker) : void
      {
         marker.named = place < 20 && (this._named & (1 << place)) != 0;
         marker.neutral = this.isNeutral(place);
         marker.waits = int(place) == this._waits;
         marker.sees((this._behind & (1 << place % 32)) != 0,(this._near & (1 << place % 32)) != 0);
      }

      private function showFallen(place:uint, marker:HUDMarker) : void
      {
         marker.fall(this._fallen[place] != undefined ? this._fallen[place] : -1,this._secondsUnit);
      }

      protected function setResearchAiming(aiming:Boolean) : void
      {
         var target:Number = aiming ? 0 : 1;
         if(target == this._researchTarget)
         {
            return;
         }
         // Finish the old tween up to now before reversing it. Repeated
         // state packets do not restart the clock; a rapid reversal never pops.
         this.onResearchFade(null);
         this._researchTarget = target;
         this._researchFade = {from:this._researchLayer.alpha,to:target,
            started:uint(getTimer()),duration:aiming ? 200 : 300};
         addEventListener(Event.ENTER_FRAME,this.onResearchFade);
      }

      protected function onResearchFade(e:Event) : void
      {
         if(this._researchFade == null)
         {
            return;
         }
         var elapsed:uint = uint(uint(getTimer()) - uint(this._researchFade.started));
         var t:Number = Math.min(1,elapsed / this._researchFade.duration);
         var eased:Number = t * t * (3 - 2 * t);
         this._researchLayer.alpha = this._researchFade.from +
            (this._researchFade.to - this._researchFade.from) * eased;
         if(t == 1)
         {
            this._researchFade = null;
            removeEventListener(Event.ENTER_FRAME,this.onResearchFade);
         }
      }

      public function register_icon_renderer(kind:uint, renderer_class:Class) : void
      {
         this._class[kind] = renderer_class;
      }
      
      public function create_player_icon(id:uint, kind:uint, baseScale:Number) : void
      {
         var renderer:HUDMarker = new this._class[kind]() as HUDMarker;
         renderer.baseScale = baseScale;
         if(kind == 0)
         {
            (renderer.textField as TextField).autoSize = TextFieldAutoSize.CENTER;
            renderer.textField.visible = false;
         }
         renderer.kind = kind;
         renderer.missionMan = id < 20 && (this._missionMen & (1 << id)) != 0;
         renderer.frozen = id < 20 && (_freezeMask & (1 << id)) != 0;
         renderer.artefactCarry = this._carriersShown;
         this._markers[id] = renderer;
         this.markersById[id] = renderer;
         renderer.visible = false;
         addChild(renderer);
         this.showFallen(id,renderer);
         this.showFriend(id,renderer);
      }
      
      public function set_enemy_icon_ids(value:Array) : void
      {
         trace("set_player_icon_ids::",value,"length::",value.length);
         _enemyIds = value;
      }
      
      // A mission's body shows another man, told on each change, maybe before its icon is made: the enemy list was
      // made of who the places showed then (one made later has him, as does the name of an icon made later).
      public function mission_man(place:uint, team:uint, name:String) : void
      {
         var at:int = this._enemyIds.indexOf(place);
         if(at != -1)
         {
            this._enemyIds.splice(at,1);
         }
         if(team == ENEMY_SIDE)
         {
            this._enemyIds.push(place);
         }
         this._missionMen |= 1 << place;
         var marker:HUDMarker = this._markers[place];
         if(marker)
         {
            marker.missionMan = true;
            marker.setName(name);
            // the game only asks to show an icon, which does not take one that shows off the screen
            if(!this.canShow(place,marker))
            {
               marker.visible = false;
            }
         }
      }
      
      public function set_player_team(team:uint) : void
      {
         _playerTeam = team;
      }
      
      public function set_player_icon_team(id:uint, team:uint) : void
      {
         this._markers[id].team = team;
      }
      
      public function set_player_icon_name(id:uint, str:String) : void
      {
         this._markers[id].setName(str);
      }
      
      public function set_player_icon_type(id:uint, type:uint) : void
      {
         this._markers[id].type = type;
      }
      
      public function set_player_icon_container(id:uint, container:Boolean) : void
      {
         this._markers[id].container = container;
      }
      
      public function set_player_icon_rotation(id:uint, rot:Number) : void
      {
         this._markers[id].rotation = rot * to_dir;
      }
      
      public function set_player_icon_label(id:uint, label:String) : void
      {
         this._markers[id].label = label;
      }
      
      public function set_player_icon_glow(id:uint, bool:Boolean) : void
      {
         this._markers[id].glow = bool;
      }
      
      public function set_player_time_interval(value:uint) : void
      {
         var _marker:HUDMarker;
         for each(_marker in this._markers)
         {
            _marker.delay = value;
         }
      }
      
      public function set_player_icon_pos(id:uint, posX:Number, posY:Number, scale:Number) : void
      {
         var renderer:HUDMarker = this._markers[id];
         if(!renderer)
         {
            return;
         }
         renderer.x = posX;
         renderer.y = posY;
         renderer.scaleX = renderer.scaleY = scale * renderer.baseScale;
      }
      
      public function set_player_icon_visible(id:uint, bool:Boolean) : void
      {
         var canBeVisible:Boolean;
         if(this._markers[id])
         {
            if(bool)
            {
               trace("set_player_icon_visible:: kind:",this._markers[id].kind,"indexInEnemys:",this._enemyIds.indexOf(id));
               canBeVisible = this.canShow(id,this._markers[id]);
               if(canBeVisible)
               {
                  this._markers[id].visible = true;
               }
            }
            else
            {
               this._markers[id].visible = false;
            }
         }
      }
      
      public function set_player_icon_props(props:Object) : void
      {
         var id:int = (props.id);
         var renderer:HUDMarker = this._markers[id];
         trace("set_player_icon_props",id,renderer);
         if(!renderer)
         {
            return;
         }
         // The native sender includes this only when it changes. Consume it
         // even when the same update hides the marker, or it stays stale on reveal.
         if(props.modifier_visible != undefined)
         {
            renderer.container = props.modifier_visible;
         }
         var iconVisible:Boolean = props.visible == true || props.visible == undefined;
         var canBeVisible:Boolean;
         var textField:TextField;
         var newName:String;
         var colorTransfor:ColorTransform;
         var color:uint;
         var filter:DropShadowFilter;
         if(iconVisible)
         {
            canBeVisible = this.canShow(id,renderer);
            trace("canBeVisible",canBeVisible,renderer.kind,props.a);
            if(canBeVisible)
            {
            if(props.visible != undefined)
            {
               renderer.visible = props.visible;
            }
            if(props.x != undefined)
            {
               renderer.x = props.x;
               renderer.y = props.y;
               renderer.scaleX = renderer.scaleY = props.z * renderer.baseScale;
            }
            }
            else
            {
               // an icon that may not show (an enemy's, a carrier's too) stays hidden
               renderer.visible = false;
               return;
            }
            textField = renderer.textField;
            trace("textField",textField);
            if(textField)
            {
               if(props.name != undefined)
               {
                  newName = props.name;
                  renderer.setName(newName);
               }
               if(props.name_visible != undefined)
               {
                  if(props.name_visible)
                  {
                     renderer.showName();
                  }
                  else
                  {
                     renderer.hideName();
                  }
               }
            }
            // an enemy shown (a replay) red whatever colour the game sends,
            // so that white is the teammates' only
            if(props.rgb != undefined || this.isEnemy(id))
            {
               colorTransfor = new ColorTransform();
               color = this.isEnemy(id) ? ENEMY_RGB : uint(props.rgb);
               colorTransfor.color = color;
               renderer.iconColour = colorTransfor;
               if(textField)
               {
                  renderer.nameColor = color;
                  if(textField.filters)
                  {
                     filter = textField.filters[0];
                     filter.color = color;
                  }
               }
            }
            if(props.a != undefined)
            {
               renderer.alpha = props.a / 255;
            }
         }
         else
         {
            renderer.visible = false;
         }
      }
      
      public function set_player_name_visible(id:uint, bool:Boolean) : void
      {
         var mk:HUDMarker = this._markers[id];
         if(!mk)
         {
            return;
         }
         if(bool)
         {
            mk.showName();
         }
         else
         {
            mk.hideName();
         }
      }
      
      public function set_player_icon_alpha(id:uint, alpha:uint) : void
      {
         var renderer:HUDMarker = this._markers[id];
         if(renderer)
         {
            renderer.alpha = alpha / 255;
         }
      }
      
      public function set_player_color(id:uint, red:uint, green:uint, blue:uint, alpha:uint = 255) : void
      {
         var color:uint = this.isEnemy(id) ? ENEMY_RGB : (red << 16 | green << 8 | blue);
         var colorTransfor:ColorTransform = new ColorTransform();
         colorTransfor.color = color;
         colorTransfor.alphaOffset = alpha - 255;
         var renderer:HUDMarker = this._markers[id];
         var filter:DropShadowFilter;
         renderer.iconColour = colorTransfor;
         if(renderer.textField)
         {
            renderer.nameColor = color;
         }
         if(renderer.textField && ((renderer.textField as TextField).filters))
         {
            filter = (renderer.textField as TextField).filters[0];
            filter.color = color;
         }
      }
   }
}

