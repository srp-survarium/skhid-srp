package survarium.controls
{
   import flash.display.Bitmap;
   import flash.display.BitmapData;
   import flash.display.MovieClip;
   import flash.display.Sprite;
   import flash.events.Event;
   import flash.geom.Point;
   import flash.geom.Rectangle;
   import flash.text.TextField;
   import flash.utils.Dictionary;
   import scaleform.clik.layout.LayoutData;
   import survarium.mission.MissionCircle;
   import survarium.mission.MissionLens;
   import survarium.mission.MissionMapCircles;
   import survarium.mission.MissionLetters;
   import survarium.mission.MissionMapLabels;
   import survarium.mission.MissionMapSidePin;
   import survarium.mission.MissionMapWorkedPin;
   import survarium.mission.MissionMapPin;
   import survarium.mission.MissionSidePin;
   import survarium.mission.MissionPin;
   import survarium.modes.ArtefactHuntState;
   import survarium.modes.MarkedPlaces;
   import survarium.modes.RevealedPlaces;

   // Whether a minimap shows is its owner's (the HUD: the setting's position, and the map): a
   // Minimap never sets its own visible. It says whether it has a map (hasMap) and dispatches
   // MAP_LOADED when setProps loads one.
   public class Minimap extends MovieClip
   {
      
      public static const MAP_LOADED:String = "minimapMapLoaded";
      
      public var minimap:MovieClip;
      
      public var compass:MovieClip;
      
      public var sizeBitmap:MovieClip;
      
      public var layoutData:LayoutData;
      
      public var compass_border:MovieClip;
      
      private const to_dir:Number = 57.29577951308232;
      
      protected var _cx:Number = 1;
      
      protected var _cy:Number = 1;
      
      protected var _px:Number = 0;
      
      protected var _py:Number = 0;
      
      protected var _map_sx:Number;
      
      protected var _map_sy:Number;
      
      protected var _map_ox:Number;
      
      protected var _map_oy:Number;
      
      protected var _icons:Object = {
         "base":Base,
         "base_highlighted":BaseHighlighted,
         "base_enemy":BaseEnemy,
         "artifact":ArtifactArrow,
         "container":ArtifactArrow,
         "flag":Flag,
         "player_blue":PlayerBlue,
         "player_red":PlayerRed,
         "player_squad":PlayerSquad,
         "player_carry":PlayerCarry,
         "player_carry_squad":PlayerSquadCarry,
         "player_local":PlayerLocal,
         "battery_spawn":SpawnIcon,
         "resupply":ResupplyIcon,
         "research_point":ResearchMinimapPoint,
         "artefact_hunt_artefact":ArtefactMinimapPoint,
         "mission_pin":MissionMapPin,
         "mission_side_pin":MissionMapSidePin,
         "mission_worked_pin":MissionMapWorkedPin
      };
      
      private static const MAP_CLASSES:Object = {
         "level_01":minimap_rudnya,
         "level_02":minimap_school,
         "level_03":minimap_base,
         "level_04":minimap_zavod,
         "test":minimap_base,
         "level_03_evn":minimap_base,
         "level_03_rain":minimap_base,
         "level_05":minimap_fort,
         "level_06":Map_06,
         "level_07":Map_07,
         "level_08":Map_08,
         "level_09":Map_09,
         "v032a_level_09":Map_09,
         "v044a_level_09":minimap_v044a_level_09,
         "v021d_level_03":minimap_v021d_level_03,
         "v021d_level_05":minimap_v021d_level_05,
         "v021d_level_06":minimap_v021d_level_06,
         "v011e_level_04":minimap_zv11e,
         "v011e_level_03":minimap_bv11,
         "cs_mp_bath":minimap_cs_mp_bath,
         "cs_mp_military_1":minimap_cs_mp_military_1,
         "cs_training_camp":minimap_cs_training_camp,
         "cs_mp_rembasa":minimap_cs_mp_rembasa,
         "soc_ug_station":minimap_soc_ug_station,
         "soc_ug_depository":minimap_soc_ug_depository,
         "cs_mp_firestation":minimap_cs_mp_firestation,
         "cop_close_combat":minimap_cop_close_combat,
         "level_21":minimap_shooting_range
      };
      
      // The corner and Tab maps display the same unmodified bitmap. Keep only the current map
      // in this HUD movie, including when two level names use the same image.
      private static var currentMap:BitmapData;

      protected var _objects:Dictionary = new Dictionary(true);
      
      protected var _objects_static:Dictionary = new Dictionary(true);
      
      protected var _rotable:Boolean = false;
      
      protected var _my_team:int = 1;

      // Until the first local update the usual default team is only a guess.
      // Faction Wars must not draw allies even on that first frame.
      private var _teamKnown:Boolean = false;
      private var _factionWars:Boolean = false;

      public function get factionWars() : Boolean
      {
         return this._factionWars;
      }

      public function set factionWars(value:Boolean) : void
      {
         if(this._factionWars == value)
            return;
         this._factionWars = value;
         if(this._data && !this._held)
            this.setData(this._data);
      }
      
      protected var _data:Object;
      
      protected var _renderers:Vector.<MinimapObject> = new Vector.<MinimapObject>();
      
      protected var _mapBitmap:Bitmap = new Bitmap();
      
      protected var _minimapProps:Object = new Object();
      
      private var _centerPlayer:Boolean = true;
      
      protected var _mapVisibleRectangle:Rectangle = null;
      
      // A mode's own objects, kept among the exe's (setResearchUnits: Research's units;
      // setArtefactHunt: Artifact Hunt's bases and artefact); the exe's last objects to add them to.
      protected var _modeObjects:Array = [];
      
      protected var _exeObjects:Object = [];
      
      public static const RESEARCH_ID:int = 0x7000;

      // Artifact Hunt's: a base HUNT_BASE_ID + its team, the artefact HUNT_ARTEFACT_ID.
      public static const HUNT_BASE_ID:int = 0x7100;

      public static const HUNT_ARTEFACT_ID:int = 0x7110;

      // Catch the Artifact's lying artefacts: CATCH_BATTERY_ID + the artefact's number.
      public static const CATCH_BATTERY_ID:int = 0x7120;

      public static const MISSION_PIN_ID:int = 0x7200;
      // The circles' marks come after the pins': one goal's and eight beside it.
      private static const MISSION_CIRCLE_ID:int = MISSION_PIN_ID + 9;
      // From the middle of the small map to its edge, where marks of what is farther stand.
      private static const MAP_REACH:Number = 105;

      // A mission's pins (MissionPanel), the goal's and those beside it, and where they were last drawn
      // ("": nowhere).
      private var _missionGoal:MissionPin = MissionPin.NONE;

      private var _missionSidePins:Array = [];
      // The names of the pins, on a map that shows them (Tab's); null on the others.
      private var _missionLabels:MissionMapLabels = null;
      private var _missionCircles:MissionMapCircles = new MissionMapCircles();
      // The labels of search circles on the corner minimap; null on maps without them.
      private var _cornerCircleLetters:MissionLetters = null;
      private var _cornerCircleLabels:Sprite = null;
      private var _cornerCircleItems:Array = [];

      private var _pinnedAt:String = "";

      // Catch the Artifact (HUD.set_game_type with mode 19).
      private var _catchBattery:Boolean = false;

      // Catch the Artifact: the places that carry an artefact (HUD.catch_battery_update; the exe lists
      // them for everyone); each one's icon is marked as Artifact Hunt's carrier's
      // (MinimapObjectPlayer.carrying), the local player's own arrow ringed (CarryRing) while he is one.
      private var _catchCarriers:Array = [];

      // Artifact Hunt: the carrier's place (an icon's player_id), -1 none; his icon is marked
      // (MinimapObjectPlayer.carrying).
      protected var _carrier:int = -1;
      private var _localRing:CarryRing;

      // The places frozen (Freeze Tag) or fallen (a mission): such a teammate's icon is in their colour
      // (MinimapObjectPlayer.mark), an enemy's as it is.
      protected var _marked:MarkedPlaces = MarkedPlaces.NONE;

      // Freeze Tag (HUD.freeze_tag_revealed): the places revealed, a team's last one fighting; an
      // enemy's icon of one is marked red (MinimapObjectPlayer.revealed). The HUD tells the Tab map, and the corner minimap by HUD.REVEALED_ON_MINIMAP.
      protected var _revealed:RevealedPlaces = RevealedPlaces.NONE;

      // The players' names by place (setPlayerNames: the Tab list's rows, id the place, which is an
      // icon's player_id) and whether they show over the icons (namesShown, HUD.showMapNames: the Tab
      // map by Alt and "Names on map", the corner minimap by "Names on minimap").
      protected var _names:Object = {};
      // The players' names that the exe told one by one (namePlayer): the list above is made only while Tab shows.
      private var _told:Object = {};

      protected var _namesShown:Boolean = false;

      // A map hidden by its setting or by Tab is held for player updates. It keeps
      // the last players' (setPlayersData) and the local player's (updatePlayerPos) and draws them
      // when it shows again. Null while the map follows every update.
      private var _held:HeldUpdates = null;

      // The numbers last written to the map's ground (update_objects), its turn (minimapRotation) and
      // the local player's arrow (updatePlayerPos, update_objectsRotation); NaN none yet. Each is
      // written again only when it changes: an update in which nothing moved leaves the map as it was
      // for the renderer (#3629). Only these functions write them.
      private var _groundX:Number = NaN;

      private var _groundY:Number = NaN;

      private var _turn:Number = NaN;

      private var _arrowX:Number = NaN;

      private var _arrowY:Number = NaN;

      private var _arrowTurn:Number = NaN;
      
      public function Minimap()
      {
         super();
         mouseChildren = false;
         mouseEnabled = false;
         this.minimap.map_ground.addChild(this._mapBitmap);
         this.minimap.map_ground.addChild(this._missionCircles);
         this.minimap.map_ground.y = 0;
         this._minimapProps["default"] = {
            "size":100,
            "posX":-256,
            "posY":-256
         };
         this._minimapProps.level_01 = {
            "size":130,
            "posX":12.558,
            "posY":-25.774
         };
         this._minimapProps.level_02 = {
            "size":110,
            "posX":21.079,
            "posY":105.098
         };
         this._minimapProps.level_03 = {
            "size":100,
            "posX":14,
            "posY":-42.196
         };
         this._minimapProps.level_04 = {
            "size":115,
            "posX":15,
            "posY":43
         };
         this._minimapProps.v011e_level_04 = {
            "size":140,
            "posX":23.302,
            "posY":43.049
         };
         this._minimapProps.v011e_level_03 = {
            "size":100,
            "posX":14.23,
            "posY":-42.196
         };
         // The STALKER maps (srp-026g/scripts/stalker-maps/ui_images.py; the frame of
         // resource-porter's render_minimap.py, docs/notes/stalker-maps.md).
         this._minimapProps.cs_mp_bath = {
            "size":73.143,
            "posX":-7.02,
            "posY":15.03
         };
         this._minimapProps.cs_mp_military_1 = {
            "size":141.527,
            "posX":-5.845,
            "posY":12.13
         };
         // Framed on the crater wall + 15 m (render_minimap.py --frame-outline training-arena.tsv).
         this._minimapProps.cs_training_camp = {
            "size":79.709,
            "posX":18.685,
            "posY":6.53
         };
         this._minimapProps.cs_mp_rembasa = {
            "size":89.164,
            "posX":2.285,
            "posY":-7.7
         };
         this._minimapProps.soc_ug_station = {
            "size":139.055,
            "posX":170.25,
            "posY":-53.8
         };
         this._minimapProps.soc_ug_depository = {
            "size":73.143,
            "posX":30.285,
            "posY":6.97
         };
         // stalker-maps-2's Fire Station (the frame of render_minimap.py on what a walker reaches, the added ways up too).
         this._minimapProps.cs_mp_firestation = {
            "size":73.143,
            "posX":-8.48,
            "posY":14.84
         };
         this._minimapProps.cop_close_combat = {
            "size":73.143,
            "posX":-418.415,
            "posY":-355.897
         };
         // The 0.69d shooting range (project_name level_21, scripts/range-069): its own minimap, 100 x 90 m
         // half-extents about (-38, 4), its height padded to 100 m for the square frame (ui.py).
         this._minimapProps.level_21 = {
            "size":100,
            "posX":-38,
            "posY":4
         };
         this._minimapProps.level_05 = {
            "size":90,
            "posX":-1.096,
            "posY":-14.211
         };
         this._minimapProps.level_06 = {
            "size":100,
            "posX":30,
            "posY":109
         };
         this._minimapProps.level_07 = {
            "size":100,
            "posX":0,
            "posY":0
         };
         this._minimapProps.level_08 = {
            "size":92,
            "posX":0,
            "posY":35
         };
         this._minimapProps.level_09 = {
            "size":140,
            "posX":0,
            "posY":-5
         };
         // London (v0.32), pack london-v032: London's minimap and frame (0.32a4's map_09.png is the same picture).
         this._minimapProps.v032a_level_09 = this._minimapProps.level_09;
         // London (v0.42), pack london-v042: 0.44a5's own minimap of the reworked map in London's frame (0.44a5's
         // hud has the same frame for level_09).
         this._minimapProps.v044a_level_09 = this._minimapProps.level_09;
         // Vostok, the Fort and Mamayev Kurgan (v0.21): 0.21d's own minimaps in 0.21d's frames (0.26g redrew the
         // three pictures; the Fort's it also framed anew, 8.9 m further east). Rudnya, School and Chemical Plant
         // (v0.21) are level_01, 02 and 04 by name: those pictures and frames are 0.21d's as they are.
         this._minimapProps.v021d_level_03 = this._minimapProps.level_03;
         this._minimapProps.v021d_level_05 = {
            "size":90,
            "posX":-10,
            "posY":-14.211
         };
         this._minimapProps.v021d_level_06 = this._minimapProps.level_06;
         this._minimapProps.level_03_rain = this._minimapProps.level_03;
         this._minimapProps.level_03_evn = this._minimapProps.level_03;
      }
      
      override public function get width() : Number
      {
         return this.compass.width;
      }
      
      override public function get height() : Number
      {
         return this.compass.height;
      }
      
      public function setPlayersData(value:Object) : void
      {
         if(this._held)
         {
            this._held.players = value;
            return;
         }
         this.setData(value);
      }

      public function get held() : Boolean
      {
         return this._held != null;
      }

      // Held, updates wait (the last of each kind); released, the last ones are drawn at once, the
      // local player's first (the players' icons are told apart against its team), as if it had
      // followed them.
      public function set held(value:Boolean) : void
      {
         if(value == this.held)
         {
            return;
         }
         if(value)
         {
            _held = new HeldUpdates();
            // A carrier or a frozen/revealed place can change before the next player update.
            _held.players = this._data;
            return;
         }
         var updates:HeldUpdates = this._held;
         _held = null;
         if(updates.local)
         {
            this.updatePlayerPos(updates.local[0],updates.local[1],updates.local[2],updates.local[3]);
         }
         if(updates.players)
         {
            this.setData(updates.players);
         }
      }

      // The Tab list's rows ({id, name}, root.list_set_players): a name for each place listed.
      public function setPlayerNames(rows:Array) : void
      {
         this._names = {};
         for each(var row:Object in rows)
         {
            this._names[row.id] = row.name;
         }
         this.showNames();
      }

      // The brief's small map over this place (metres: x, z); null before the match's map is known.
      public function lensOf(place:Point) : MissionLens
      {
         if(!this.hasMap)
         {
            return null;
         }
         var onMap:Point = new Point(place.x * this._cx - this._map_ox,-place.y * this._cy - this._map_oy);
         return new MissionLens(currentMap,onMap,this._cx,this._cy);
      }

      // The name of the player at `place` as a mission's captions write it, for `nameOf`: it stays when he leaves.
      public function namePlayer(place:int, name:String) : void
      {
         if(name.length > 0)
         {
            this._told[place] = name;
         }
      }

      // The name of the player at `place`: the list's, else the one told; "" where neither has him.
      public function nameOf(place:int) : String
      {
         if(this._names != null && this._names[place])
         {
            return this._names[place];
         }
         return this._told[place] != undefined ? this._told[place] : "";
      }

      public function get namesShown() : Boolean
      {
         return this._namesShown;
      }

      public function set namesShown(value:Boolean) : void
      {
         if(this._namesShown == value)
         {
            return;
         }
         _namesShown = value;
         this.showNames();
      }

      // The name a player's icon shows: its place's while the names are shown, never the local
      // player's own, none for a place the list has no row for.
      private function shownName(player:Object) : String
      {
         if(!this._namesShown || Boolean(player.is_local_player))
         {
            return null;
         }
         var name:* = this._names[player.player_id];
         return name is String && name != "" ? name : null;
      }

      // Each player icon of the last update shows the name it should (an icon keeps its label and
      // changes it only when the name does).
      private function showNames() : void
      {
         var icon:MinimapObjectPlayer;
         if(!this._data)
         {
            return;
         }
         for each(var player:Object in this._data)
         {
            icon = this._objects[player.player_id] as MinimapObjectPlayer;
            if(icon)
            {
               icon.showName(this.shownName(player));
            }
         }
      }
      
      // Research's units (HUD.research_update): [{cp_id, pos_x, pos_y, owner,
      // capturing, progress}], drawn with the exe's objects.
      public function setResearchUnits(units:Array, ownTeam:uint) : void
      {
         var i:int = 0;
         var point:ResearchMinimapPoint;
         this._modeObjects = [];
         while(i < units.length)
         {
            this._modeObjects.push({
               "id":RESEARCH_ID + units[i].cp_id,
               "type":"research_point",
               "pos_x":units[i].pos_x,
               "pos_y":units[i].pos_y
            });
            i++;
         }
         this.setObjectData(this._exeObjects);
         i = 0;
         while(i < units.length)
         {
            point = this._objects_static[RESEARCH_ID + units[i].cp_id] as ResearchMinimapPoint;
            if(point)
            {
               point.setState(units[i].cp_id,units[i].owner,units[i].capturing,units[i].progress,ownTeam);
            }
            i++;
         }
      }
      
      // Artifact Hunt (mode 13, HUD.artefact_hunt_update): the bases (the game's own team's
      // highlighted while its viewed player carries, 0.46c2's base_highlighted), the artefact while it
      // lies, the carrier's icon marked; null takes them away.
      public function setArtefactHunt(state:ArtefactHuntState) : void
      {
         var carrier:int = state == null ? -1 : state.carrier;
         this._modeObjects = [];
         if(state != null)
         {
            for each(var base:Object in state.bases)
            {
               this._modeObjects.push({
                  "id":HUNT_BASE_ID + base.team,
                  "type":!state.isOwn(base.team) ? "base_enemy" : (state.viewerCarries ? "base_highlighted" : "base"),
                  "pos_x":base.x,
                  "pos_y":base.y
               });
            }
            if(state.artefact == ArtefactHuntState.LYING)
            {
               this._modeObjects.push({
                  "id":HUNT_ARTEFACT_ID,
                  "type":"artefact_hunt_artefact",
                  "pos_x":state.x,
                  "pos_y":state.y
               });
            }
         }
         this.setObjectData(this._exeObjects);
         this._localRing = CarryRing.update(this.minimap.player,this._localRing,state != null && state.viewerCarries);
         if(carrier != this._carrier)
         {
            this._carrier = carrier;
            if(this._data && !this._held)
            {
               this.setData(this._data);
            }
         }
      }

      public function setMissionCircles(circles:Array) : void
      {
         this.drawMissionCircles(circles);
         this.followMissionPins();
      }

      // Drawn anew for another map, as its scale is another.
      private function drawMissionCircles(circles:Array) : void
      {
         this._missionCircles.draw(circles,this._cx,this._cy,this._map_ox,this._map_oy);
         this.rebuildCornerCircleLabels();
      }

      // Enables yellow labels under search circles on the corner minimap.
      public function nameCornerCircles(letters:MissionLetters) : void
      {
         this._cornerCircleLetters = letters;
         if(this._cornerCircleLabels == null)
         {
            this._cornerCircleLabels = new Sprite();
            this._cornerCircleLabels.mouseEnabled = this._cornerCircleLabels.mouseChildren = false;
            this.minimap.addChild(this._cornerCircleLabels);
         }
         this.rebuildCornerCircleLabels();
      }

      private function rebuildCornerCircleLabels() : void
      {
         if(this._cornerCircleLabels == null || this._cornerCircleLetters == null)
         {
            return;
         }
         while(this._cornerCircleLabels.numChildren > 0)
         {
            this._cornerCircleLabels.removeChildAt(0);
         }
         this._cornerCircleItems = [];
         if(!this._centerPlayer || isNaN(this._cx) || isNaN(this._cy))
         {
            return;
         }
         this.minimap.addChild(this._cornerCircleLabels);
         for each(var circle:MissionCircle in this._missionCircles.circles)
         {
            if(circle.label.length == 0)
            {
               continue;
            }
            var holder:Sprite = new Sprite();
            holder.mouseEnabled = holder.mouseChildren = false;
            var text:TextField = this._cornerCircleLetters.field(11,0xF1E545);
            text.text = circle.label;
            text.x = Math.round(-text.width / 2);
            text.y = Math.round(circle.radius * this._cy) + 2;
            holder.addChild(text);
            holder.rotation = -this.minimap.rotation;
            holder.x = circle.x * this._cx - this._px;
            holder.y = -circle.z * this._cy - this._py;
            this._cornerCircleLabels.addChild(holder);
            this._cornerCircleItems.push({"circle":circle,"holder":holder});
         }
      }

      // This map names the mission's pins, in these letters.
      public function nameMissionPins(letters:MissionLetters) : void
      {
         _missionLabels = new MissionMapLabels(letters);
         this.minimap.addChild(this._missionLabels);
      }

      public function setMissionPins(goal:MissionPin, marks:Array) : void
      {
         _missionGoal = goal;
         _missionSidePins = marks;
         this.followMissionPins();
      }

      // At new pins and at each update of the players, as one may stand on a player: drawn when one moved.
      private function followMissionPins() : void
      {
         var pins:Array = [];
         for(var i:int = 0; i < this._missionSidePins.length; i++)
         {
            var mark:MissionSidePin = this._missionSidePins[i];
            this.addMissionPin(pins,MISSION_PIN_ID + 1 + i,"mission_side_pin",mark.pin);
         }
         // A circle that is all out of the small map has a mark, which stands at the map's edge.
         for(var c:int = 0; c < this._missionCircles.circles.length; c++)
         {
            var circle:MissionCircle = this._missionCircles.circles[c];
            if(this.isOutOfSight(circle))
            {
               this.addMissionPin(pins,MISSION_CIRCLE_ID + c,"mission_pin",circle.pin);
            }
         }
         // Last, so that the goal's lies over the others.
         this.addMissionPin(pins,MISSION_PIN_ID,"mission_pin",this._missionGoal);
         var drawn:String = pins.map(function(pin:Object, index:int, all:Array) : String
         {
            return pin.id + " " + pin.type + " " + pin.pos_x + " " + pin.pos_y;
         }).join();
         if(this._missionLabels != null)
         {
            drawn += [this.scaleX].concat(this._missionSidePins.map(function(mark:MissionSidePin, i:int, all:Array) : String
            {
               return mark.label;
            })).concat(this._missionCircles.circles.map(function(circle:MissionCircle, i:int, all:Array) : String
            {
               return circle.x + "," + circle.z + "," + circle.radius + ":" + circle.label;
            })).join("|");
         }
         if(drawn == this._pinnedAt)
         {
            return;
         }
         _pinnedAt = drawn;
         _modeObjects = pins;
         this.setObjectData(this._exeObjects);
         this.labelMissionPins();
      }

      private function labelMissionPins() : void
      {
         if(this._missionLabels == null || !this.hasMap)
         {
            return;
         }
         var named:Array = [];
         var marks:Array = [];
         for each(var pin:Object in this._modeObjects)
         {
            var instance:MinimapObject = this._objects_static[pin.id];
            if(instance == null)
            {
               continue;
            }
            var box:Rectangle = instance.getBounds(this.minimap);
            marks.push(box);
            var side:int = pin.id - MISSION_PIN_ID - 1;
            if(side >= 0 && side < this._missionSidePins.length && this._missionSidePins[side].label.length > 0)
            {
               named.push({label:this._missionSidePins[side].label,box:box});
            }
         }
         for each(var circle:MissionCircle in this._missionCircles.circles)
         {
            if(circle.label.length == 0)
            {
               continue;
            }
            var cx:Number = this.minimap.map_ground.x + circle.x * this._cx - this._map_ox;
            var cy:Number = this.minimap.map_ground.y - circle.z * this._cy - this._map_oy;
            var rx:Number = circle.radius * this._cx;
            var ry:Number = circle.radius * this._cy;
            named.push({label:circle.label,box:new Rectangle(cx - rx,cy - ry,rx * 2,ry * 2),colour:0xF1E545});
         }
         // over the pins, as they are made anew
         this.minimap.addChild(this._missionLabels);
         this._missionLabels.show(named,marks,this.getVisibleRectangle(),this.scaleX);
      }

      private function isOutOfSight(circle:MissionCircle) : Boolean
      {
         if(!this._centerPlayer)
         {
            return false;
         }
         var x:Number = circle.x * this._cx - this._px;
         var y:Number = -circle.z * this._cy - this._py;
         return Math.sqrt(x * x + y * y) > MAP_REACH + circle.radius * this._cx;
      }

      private function addMissionPin(pins:Array, id:int, type:String, pin:MissionPin) : void
      {
         if(pin.isWorked)
         {
            type = "mission_worked_pin";
         }
         var at:Point = pin.onMap(this._data);
         if(at != null)
         {
            pins.push({
               "id":id,
               "type":type,
               "pos_x":at.x,
               "pos_y":at.y
            });
         }
      }

      public function get catchBattery() : Boolean
      {
         return this._catchBattery;
      }

      // A change draws the players again.
      public function set catchBattery(value:Boolean) : void
      {
         if(value == this._catchBattery)
         {
            return;
         }
         _catchBattery = value;
         if(this._data && !this._held)
         {
            this.setData(this._data);
         }
      }

      // Catch the Artifact (HUD.catch_battery_update): the lying artefacts ({x, y}, the exe's minimap
      // coordinates), drawn as Artifact Hunt's lying artefact ("artefact_hunt_artefact"), and the
      // carriers' places; [] and [] take them away.
      public function setCatchBattery(batteries:Array, carriers:Array) : void
      {
         this._modeObjects = [];
         for(var i:int = 0; i < batteries.length; i++)
         {
            this._modeObjects.push({
               "id":CATCH_BATTERY_ID + i,
               "type":"artefact_hunt_artefact",
               "pos_x":batteries[i].x,
               "pos_y":batteries[i].y
            });
         }
         this.setObjectData(this._exeObjects);
         var changed:Boolean = carriers.join(",") != this._catchCarriers.join(",");
         this._catchCarriers = carriers;
         if(changed && this._data && !this._held)
         {
            this.setData(this._data);
         }
         this.ringCatchCarrier();
      }

      // The local player's arrow ringed while he carries an artefact in Catch the Artifact.
      private function ringCatchCarrier() : void
      {
         var carries:Boolean = false;
         if(this._catchBattery && this._data)
         {
            for(var i:int = 0; i < this._data.length; i++)
            {
               var player:Object = this._data[i];
               if(Boolean(player.is_local_player) && this.catchCarrier(player.player_id))
               {
                  carries = true;
               }
            }
         }
         this._localRing = CarryRing.update(this.minimap.player,this._localRing,carries);
      }

      private function catchCarrier(place:*) : Boolean
      {
         return this._catchBattery && this._catchCarriers.indexOf(int(place)) >= 0;
      }

      public function setObjectData(exeObjects:Object) : void
      {
         var _obj:Object = null;
         var i:int = 0;
         var value:Array = [];
         this._exeObjects = exeObjects;
         while(i < exeObjects.length)
         {
            value.push(exeObjects[i]);
            i++;
         }
         value = value.concat(this._modeObjects);
         i = 0;
         while(i < value.length)
         {
            _obj = value[i];
            if(!this._objects_static[_obj.id] || !(this._objects_static[_obj.id] is (this._icons[_obj.type] as Class)))
            {
               this.registerObject(_obj.id,_obj.type,_obj.pos_x,_obj.pos_y,this._objects_static);
            }
            else
            {
               this.updateObjectPos(_obj.id,_obj.pos_x,_obj.pos_y,0,this._objects_static);
            }
            i++;
         }
         this.clear_objects(this._objects_static);
         this.update_objects();
      }

      public function set marked(places:MarkedPlaces) : void
      {
         if(places == this._marked)
         {
            return;
         }
         _marked = places;
         if(this._data && !this._held)
         {
            this.setData(this._data);
         }
      }
      
      public function set revealed(places:RevealedPlaces) : void
      {
         if(places == this._revealed)
         {
            return;
         }
         _revealed = places;
         if(this._data && !this._held)
         {
            this.setData(this._data);
         }
      }

      public function clear_minimap() : void
      {
         var _inst:MinimapObject = null;
         if(this._held)
         {
            _held = new HeldUpdates();
         }
         // no players to draw again (frozen, setArtefactHunt) until the next update
         this._data = null;
         this._teamKnown = false;
         this._objects = new Dictionary(true);
         this._objects_static = new Dictionary(true);
         this._modeObjects = [];
         this._pinnedAt = "";
         this._exeObjects = [];
         this._carrier = -1;
         this._catchCarriers = [];
         var i:int = 0;
         while(i < this._renderers.length)
         {
            _inst = this._renderers[i];
            if(_inst.parent != null)
            {
               _inst.parent.removeChild(_inst);
            }
            i++;
         }
         // a second clear (the next match's) no longer finds the last match's icons
         this._renderers = new Vector.<MinimapObject>();
         if(this._cornerCircleLabels != null)
         {
            while(this._cornerCircleLabels.numChildren > 0)
            {
               this._cornerCircleLabels.removeChildAt(0);
            }
         }
         this._cornerCircleItems = [];
      }
      
      // A player's icon follows the data of every update: the local team
      // (update_local_player) can come after the other players, as for a game
      // that joined late, whose allies are in the world before it spawns.
      private function setData(value:Object) : void
      {
         var _obj:Object = null;
         var tp:String = null;
         this._data = value;
         var l:uint = uint(this._data.length);
         trace("players::",l,">>>>>>>>>>>>>>>>\n");
         var i:int = 0;
         while(i < l)
         {
            _obj = this._data[i];
            if(this._factionWars && !Boolean(_obj.is_local_player) && (!this._teamKnown || _obj.team == this._my_team))
            {
               // Skipping the update removes an existing icon in clear_objects, name included.
               i++;
               continue;
            }
            tp = this.playerIcon(_obj);
            if(!(this._objects[_obj.player_id] is (this._icons[tp] as Class)))
            {
               trace("register::",_obj.player_id,tp,_obj.team,this._my_team,_obj.type);
               this.registerObject(_obj.player_id,tp,_obj.player_pos_x,_obj.player_pos_y,this._objects,_obj.type);
            }
            else
            {
               trace("update::",_obj.player_id);
               MinimapObjectPlayer(this._objects[_obj.player_id]).type = _obj.type;
               this.updateObjectPos(_obj.player_id,_obj.player_pos_x,_obj.player_pos_y,0,this._objects);
            }
            MinimapObjectPlayer(this._objects[_obj.player_id]).carrying = _obj.player_id == this._carrier || this.catchCarrier(_obj.player_id);
            var marked:Boolean = this.markedTeammate(_obj);
            MinimapObjectPlayer(this._objects[_obj.player_id]).mark = marked ? this._marked.colour : NaN;
            MinimapObjectPlayer(this._objects[_obj.player_id]).blinking = marked && this._marked.blinks;
            MinimapObjectPlayer(this._objects[_obj.player_id]).revealed = this.revealedEnemy(_obj);
            i++;
         }
         this.clear_objects(this._objects);
         if(this._namesShown)
         {
            this.showNames();
         }
         this.followMissionPins();
         this.update_objects();
         if(this._catchBattery)
         {
            this.ringCatchCarrier();
         }
      }

      // An enemy of the local player who is revealed (the exe lists him whatever his spotted time).
      private function revealedEnemy(player:Object) : Boolean
      {
         return player.team != this._my_team && this._revealed.has(player.player_id);
      }

      // A teammate of the local player (not himself) who is frozen or fallen.
      private function markedTeammate(player:Object) : Boolean
      {
         return player.team == this._my_team && !Boolean(player.is_local_player) && this._marked.has(player.player_id);
      }

      // The icon of a player of update_players, against the local team now.
      private function playerIcon(player:Object) : String
      {
         var ally:Boolean = player.team == this._my_team;
         if(ally && Boolean(player.is_local_player))
         {
            return "player_local";
         }
         if(ally && Boolean(player.is_carrying_item))
         {
            return player.is_squad_player == true ? "player_carry_squad" : "player_carry";
         }
         if(player.is_squad_player == true)
         {
            return "player_squad";
         }
         return ally ? "player_blue" : "player_red";
      }
      
      private function clear_objects(target:Dictionary) : void
      {
         var _inst:MinimapObject = null;
         var instPos:int = 0;
         var l:uint = 0;
         var i:int = 0;
         var _objects:Dictionary = target;
         trace("clear_objects:: _renderers",this._renderers.length);
         var toDelete:Array = null;
         for each(_inst in _objects)
         {
            if(!_inst.updated)
            {
               if(!toDelete)
               {
                  toDelete = [];
               }
               toDelete.push(_inst.index);
               instPos = this._renderers.indexOf(_inst);
               if(instPos != -1)
               {
                  this._renderers.splice(instPos,1);
               }
               if(_inst is MinimapObjectBasix)
               {
                  this.minimap.removeChild(_inst);
               }
               else
               {
                  this.minimap._players.removeChild(_inst);
               }
            }
         }
         if(Boolean(toDelete))
         {
            l = toDelete.length;
            i = 0;
            while(i < l)
            {
               delete _objects[toDelete[i]];
               i++;
            }
         }
      }
      
      private function angle_diff(a:int, n:int) : int
      {
         var angle:int = 0;
         angle = a - n;
         if(angle > 180)
         {
            angle -= 360;
         }
         else if(angle < -180)
         {
            angle += 360;
         }
         return angle;
      }
      
      public function get centerPlayer() : Boolean
      {
         return this._centerPlayer;
      }
      
      public function set centerPlayer(value:Boolean) : void
      {
         this._centerPlayer = value;
      }
      
      public function get minimapRotation() : Number
      {
         return this.minimap.rotation;
      }
      
      public function set minimapRotation(value:Number) : void
      {
         if(int(value) != this._turn)
         {
            this.minimap.rotation = int(value);
            this.compass_border.rotation = this.minimap.rotation;
            this._turn = int(value);
         }
         this.update_objectsRotation();
      }
      
      public function get playerX() : Number
      {
         return this._px / this._cx;
      }
      
      public function set playerX(_x:Number) : void
      {
         this._px = _x * this._cx;
         this.update_objects();
      }
      
      public function get playerY() : Number
      {
         return this._py / this._cy;
      }
      
      public function set playerY(_y:Number) : void
      {
         this._py = _y * this._cy;
         this.update_objects();
      }
      
      public function setRotable(value:Boolean) : void
      {
         this._rotable = value;
         if(!value)
         {
            this.minimapRotation = 0;
         }
      }
      
      public function setProps(value:Object) : void
      {
         var _obj:Object = null;
         var max_map_size:int = 0;
         trace("*************setProps::",value.map);
         if(!this._minimapProps[value.map])
         {
            value.map = "level_09";
         }
         if(Boolean(this._minimapProps[value.map]))
         {
            _obj = this._minimapProps[value.map];
         }
         else
         {
            _obj = this._minimapProps["default"];
         }
         this._map_sx = _obj.size * 2;
         this._map_sy = _obj.size * 2;
         var mapClass:Class = MAP_CLASSES[value.map];
         if(!(currentMap is mapClass))
         {
            currentMap = new mapClass();
         }
         var _mapb:BitmapData = currentMap;
         this._cx = _mapb.width / this._map_sx;
         this._cy = _mapb.height / this._map_sy;
         if(this._centerPlayer)
         {
            this._map_ox = (_obj.posX - _obj.size) * this._cx;
            this._map_oy = (-_obj.posY - _obj.size) * this._cy;
         }
         else
         {
            this._map_ox = (_obj.posX - _obj.size) * this._cx;
            this._map_oy = (-_obj.posY - _obj.size) * this._cy;
         }
         max_map_size = 610;
         var max_size:int = Math.sqrt(max_map_size * max_map_size + max_map_size * max_map_size) * 2;
         if(Boolean(this.sizeBitmap))
         {
            this.sizeBitmap.width = max_size;
            this.sizeBitmap.height = max_size;
         }
         if(this._mapBitmap.bitmapData !== _mapb)
         {
            this._mapVisibleRectangle = null;
            this._mapBitmap.bitmapData = _mapb;
         }
         this.drawMissionCircles(this._missionCircles.circles);
         dispatchEvent(new Event(MAP_LOADED));
      }
      
      // No map until the first setProps (a match's map), the last one loaded after that.
      public function get hasMap() : Boolean
      {
         return this._mapBitmap.bitmapData != null;
      }
      
      public function getMapSize() : Point
      {
         if(!this._mapBitmap.bitmapData)
         {
            return new Point();
         }
         return new Point(this._mapBitmap.bitmapData.width,this._mapBitmap.bitmapData.height);
      }
      
      public function getVisibleRectangle() : Rectangle
      {
         // Only the Tab layout needs the cropped bounds, and only once per image.
         var bitmap:BitmapData = this._mapBitmap.bitmapData;
         if(this._mapVisibleRectangle == null && bitmap != null)
         {
            this._mapVisibleRectangle = bitmap.getColorBoundsRect(16777215,0,false);
            if(this._mapVisibleRectangle.width == 0)
            {
               this._mapVisibleRectangle = bitmap.rect;
            }
         }
         return this._mapVisibleRectangle;
      }
      
      public function updatePlayerPos(posX:Number, posY:Number, rot:Number, team:uint = 23) : void
      {
         if(this._held)
         {
            this._held.keepLocal(posX,posY,rot,team);
            return;
         }
         var changed:Boolean = !this._teamKnown || this._my_team != team;
         this._my_team = team;
         this._teamKnown = team <= 1;
         if(this._factionWars && changed && this._data)
            this.setData(this._data);
         if(this._centerPlayer)
         {
            this._px = posX * this._cx;
            this._py = posY * this._cy;
         }
         else
         {
            this.placeArrow(-this._map_ox + posX * this._cx,-this._map_oy + posY * this._cy);
            this._px = posX * this._cx;
            this._py = posY * this._cy;
         }
         if(this._rotable)
         {
            this.minimapRotation = rot * this.to_dir;
         }
         else
         {
            this.turnArrow(-rot * this.to_dir);
         }
         this.update_objects();
      }

      private function placeArrow(x:Number, y:Number) : void
      {
         if(x != this._arrowX)
         {
            this.minimap.player.x = x;
            this._arrowX = x;
         }
         if(y != this._arrowY)
         {
            this.minimap.player.y = y;
            this._arrowY = y;
         }
      }

      private function turnArrow(rotation:Number) : void
      {
         if(rotation != this._arrowTurn)
         {
            this.minimap.player.rotation = rotation;
            this._arrowTurn = rotation;
         }
      }

      private function placeGround(x:Number, y:Number) : void
      {
         if(x != this._groundX)
         {
            this.minimap.map_ground.x = x;
            this._groundX = x;
         }
         if(y != this._groundY)
         {
            this.minimap.map_ground.y = y;
            this._groundY = y;
         }
      }
      
      public function update_objectsRotation() : void
      {
         var _inst:MinimapObject = null;
         var turn:Number;
         var i:int = 0;
         while(i < this._renderers.length)
         {
            if(this._renderers[i])
            {
               _inst = this._renderers[i];
               turn = -this.minimap.rotation + _inst.rotation_value;
               if(turn != _inst.turned)
               {
                  _inst.rotation = turn;
                  _inst.turned = turn;
               }
            }
            i++;
         }
         this.turnArrow(-this.minimap.rotation);
         for each(var item:Object in this._cornerCircleItems)
         {
            item.holder.rotation = -this.minimap.rotation;
         }
      }
      
      public function updateObjectPos(_id:int, posX:Number, posY:Number, rot:Number, target:Dictionary) : void
      {
         var _objects:Dictionary = target;
         var _inst:MinimapObject = _objects[_id];
         _inst.xx = posX;
         _inst.yy = posY;
         _inst.rotation_value = -rot * this.to_dir;
         _inst.updated = true;
      }
      
      private function point_direction(x1:Number, y1:Number, x2:Number, y2:Number) : Number
      {
         return Math.atan2(y1 - y2,x2 - x1);
      }
      
      private function len_x(len:Number, dir:Number) : Number
      {
         return -len * Math.cos(dir);
      }
      
      private function len_y(len:Number, dir:Number) : Number
      {
         return len * Math.sin(dir);
      }
      
      private function point_distance(x1:Number, y1:Number, x2:Number, y2:Number) : Number
      {
         return (x1 - x2) * (x1 - x2) + (y1 - y2) * (y1 - y2);
      }
      
      // Every local player's and players' update (25 a second each): an icon given the place it was
      // given last stays where that put it, on the edge too (#3629).
      protected function update_objects() : void
      {
         var _inst:MinimapObject = null;
         var _dir:Number = NaN;
         var placeX:Number;
         var placeY:Number;
         if(this._centerPlayer)
         {
            this.placeGround(-this._px + this._map_ox,-this._py + this._map_oy);
         }
         else
         {
            this.placeGround(0,0);
         }
         var i:int = 0;
         while(i < this._renderers.length)
         {
            _inst = this._renderers[i];
            if(this._centerPlayer)
            {
               placeX = _inst.xx * this._cx - this._px;
               placeY = _inst.yy * this._cy - this._py;
            }
            else
            {
               placeX = -this._map_ox + _inst.xx * this._cx;
               placeY = -this._map_oy + _inst.yy * this._cy;
            }
            trace("updatePosistion::",_inst);
            _inst.updated = false;
            if(placeX != _inst.placedX || placeY != _inst.placedY)
            {
               _inst.x = placeX;
               _inst.y = placeY;
               if(this._centerPlayer)
               {
                  if(_inst is MinimapObjectBasix && this.point_distance(_inst.x,_inst.y,0,0) > 11025)
                  {
                     _dir = this.point_direction(_inst.x,_inst.y,0,0);
                     _inst.x = this.len_x(105,_dir);
                     _inst.y = this.len_y(105,_dir);
                  }
               }
               _inst.placedX = placeX;
               _inst.placedY = placeY;
            }
            i++;
         }
         if(this._centerPlayer && this._cornerCircleItems.length > 0)
         {
            for each(var item:Object in this._cornerCircleItems)
            {
               var circle:MissionCircle = item.circle;
               item.holder.x = circle.x * this._cx - this._px;
               item.holder.y = -circle.z * this._cy - this._py;
            }
         }
      }
      
      protected function changeObject(_id:int, type_nm:String) : void
      {
         var _inst:MinimapObject = this._objects[_id];
         if(_inst is MinimapObjectBasix)
         {
            this.minimap.removeChild(_inst);
         }
         else
         {
            this.minimap._players.removeChild(_inst);
         }
      }
      
      protected function registerObject(_id:int, type_nm:String, posX:Number, posY:Number, target:Dictionary, playerClass:int = -1) : void
      {
         var pos:int = 0;
         var _objects:Dictionary = target;
         var type:Class = this._icons[type_nm];
         if(!(type is Class))
         {
            throw new Error("Minimap::WrongObjectType: " + type_nm);
         }
         var _inst:MinimapObject = _objects[_id];
         if(Boolean(_inst))
         {
            pos = this._renderers.indexOf(_inst);
            if(pos != -1)
            {
               this._renderers.splice(pos,1);
            }
            delete _objects[_id];
            if(_inst is MinimapObjectBasix)
            {
               this.minimap.removeChild(_inst);
            }
            else
            {
               this.minimap._players.removeChild(_inst);
            }
         }
         _inst = new type();
         _inst.index = _id;
         _inst.updated = true;
         this._renderers.push(_inst);
         _inst.x = posX * this._cx - this._px;
         _inst.y = posY * this._cy - this._py;
         _inst.xx = posX;
         _inst.yy = posY;
         _objects[_id] = _inst;
         if(_inst is MinimapObjectPlayer)
         {
            (_inst as MinimapObjectPlayer).type = playerClass;
         }
         if(_inst is MinimapObjectBasix)
         {
            this.minimap.addChild(_inst);
         }
         else
         {
            this.minimap._players.addChild(_inst);
         }
      }
   }
}

// What a held Minimap keeps: the last players' update (setPlayersData) and the local player's
// (updatePlayerPos: x, y, rotation, team), each null until one comes.
class HeldUpdates
{
   public var players:Object = null;

   public var local:Array = null;

   // The local player's last update, in the one array a hold keeps: none made each update.
   public function keepLocal(x:Number, y:Number, rotation:Number, team:uint) : void
   {
      if(this.local == null)
      {
         this.local = [x,y,rotation,team];
         return;
      }
      this.local[0] = x;
      this.local[1] = y;
      this.local[2] = rotation;
      this.local[3] = team;
   }
}
