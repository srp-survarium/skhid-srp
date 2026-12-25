package survarium.mission
{
   import flash.display.Shape;
   import flash.display.Sprite;
   import flash.filters.DropShadowFilter;
   import flash.geom.Point;
   import flash.text.TextField;
   import survarium.data.LocalizationData;

   // What an enemy does, or that a mate has fallen, in one line over where the captions stand (over a talk): a
   // dart to where he was, which turns as the player turns, his name (an enemy's in the kill list's red, a fallen
   // mate's in orange) and what he does in white. A large one (an alarm, a grenade, a mate down) is bigger and
   // stays longer, and a small one never takes its place. A mate who falls while a fall is told joins its line;
   // an alarm waits for that line to go, a grenade takes its place at once.
   public class MissionEnemy extends Sprite
   {
      private static const ENEMY_COLOUR:uint = 0xF0505A;
      private static const LARGE_SIZE:Number = 32;
      private static const SMALL_SIZE:Number = 27;
      private static const LARGE_MS:int = 3600;
      private static const SMALL_MS:int = 2600;
      // The dart's place before the name, and its half length.
      private static const DART_ROOM:Number = 36;
      private static const DART_AT:Number = 12;
      private static const LARGE_DART:Number = 15;
      private static const SMALL_DART:Number = 12.5;
      private static const WORD_GAP:Number = 3;
      private static const GROUND_SIDE:Number = 180;
      private static const GROUND_ABOVE:Number = 14;
      private static const GROUND_BELOW:Number = 14;
      private static const GROUND_ALPHA:Number = 0.66;
      // The widest a fallen mate's name may be.
      private static const NAME_WIDEST:Number = 260;

      private var _letters:MissionLetters;
      private var _ground:MissionShade = new MissionShade();
      private var _dart:Shape = new Shape();
      // The line's texts from the left.
      private var _texts:Array = [];
      // The fallen mates the line names; none: an enemy's line.
      private var _fallen:Array = [];
      // An alarm that waits for a fall's line to go: tell's values; null: none.
      private var _waiting:Array = null;
      private var _large:Boolean = false;
      private var _span:MissionSpan = MissionSpan.OVER;
      // Where he was, on the minimap's plane (metres).
      private var _at:Point = new Point();
      private var _screenWidth:Number = 0;
      private var _player:Point = new Point();
      private var _heading:Number = 0;

      public function MissionEnemy(letters:MissionLetters)
      {
         _letters = letters;
         _ground.alpha = GROUND_ALPHA;
         _dart.filters = [new DropShadowFilter(2,90,0,0.7,4,4,1)];
         visible = false;
      }

      // The dictionary key of what he does; null for a kind it does not know.
      public static function words(kind:String) : String
      {
         switch(kind)
         {
            case "alarm": return "st_srp_hud_enemy_alarm";
            case "grenade": return "st_srp_hud_enemy_grenade";
            case "noticed": return "st_srp_hud_enemy_noticed";
            case "searching": return "st_srp_hud_enemy_searching";
            case "calmed": return "st_srp_hud_enemy_calmed";
            case "holding": return "st_srp_hud_enemy_holding";
            case "falling-back": return "st_srp_hud_enemy_falling_back";
            case "attacking": return "st_srp_hud_enemy_attacking";
            case "calling-help": return "st_srp_hud_enemy_calling_help";
         }
         return null;
      }

      // `kind` is one of `words`'; `x` and `z`: where he is, in the world's metres. While a large one shows, a small
      // one is not told.
      public function tell(kind:String, name:String, x:Number, z:Number, now:int) : void
      {
         var large:Boolean = kind == "alarm" || kind == "grenade" || kind == "attacking" || kind == "calling-help";
         if(fallShows(now))
         {
            if(kind == "alarm")
            {
               _waiting = [kind,name,x,z];
            }
            if(kind != "grenade")
            {
               return;
            }
         }
         else if(!large && _large && _span.strength(now) > 0)
         {
            return;
         }
         _fallen = [];
         _waiting = null;
         show([[name,ENEMY_COLOUR],[LocalizationData.getName(words(kind)),MissionLetters.WHITE]],large,
            new Point(x,-z),ENEMY_COLOUR,now);
      }

      // A mate has fallen, at `at` on the minimap's plane (null: not known where, so no dart).
      public function mateDown(name:String, at:Point, now:int) : void
      {
         _fallen = fallShows(now) ? _fallen.concat(name) : [name];
         show(fallWords(_fallen),true,at,MissionFallen.COLOUR,now);
      }

      private function fallShows(now:int) : Boolean
      {
         return _fallen.length > 0 && _span.strength(now) > 0;
      }

      // The fall's line in parts, [text, colour] each: "<name> is down!", or "<names> and <name> are down!".
      private function fallWords(names:Array) : Array
      {
         var cut:Array = names.map(this.cutName);
         if(cut.length == 1)
         {
            return [[cut[0],MissionFallen.COLOUR],[LocalizationData.getName("st_srp_hud_mate_down"),MissionLetters.WHITE]];
         }
         var line:String = LocalizationData.getName("st_srp_hud_mates_down");
         var parts:Array = [];
         var values:Array = [cut.slice(0,-1).join(", "),cut[cut.length - 1]];
         for(var i:int = 0; i < values.length; i++)
         {
            var gap:int = line.indexOf("%" + (i + 1) + "$s");
            parts.push([line.substring(0,gap),MissionLetters.WHITE],[values[i],MissionFallen.COLOUR]);
            line = line.substr(gap + 4);
         }
         parts.push([line,MissionLetters.WHITE]);
         return parts;
      }

      private function cutName(name:String, index:int, all:Array) : String
      {
         return _letters.cut(name,LARGE_SIZE,NAME_WIDEST);
      }

      private function show(parts:Array, large:Boolean, at:Point, dartColour:uint, now:int) : void
      {
         _large = large;
         _span = new MissionSpan(now + (large ? LARGE_MS : SMALL_MS));
         _at = at;
         while(numChildren > 0)
         {
            removeChildAt(0);
         }
         addChild(_ground);
         _texts = [];
         var size:Number = large ? LARGE_SIZE : SMALL_SIZE;
         for each(var part:Array in parts)
         {
            var text:String = String(part[0]).replace(/^ +| +$/g,"");
            if(text.length > 0)
            {
               var field:TextField = _letters.field(size,part[1]);
               field.text = text;
               _texts.push(field);
               addChild(field);
            }
         }
         if(at != null)
         {
            var half:Number = large ? LARGE_DART : SMALL_DART;
            _dart.graphics.clear();
            _dart.graphics.beginFill(dartColour);
            _dart.graphics.moveTo(0,-half);
            _dart.graphics.lineTo(half * 0.8,half);
            _dart.graphics.lineTo(0,half * 0.44);
            _dart.graphics.lineTo(-half * 0.8,half);
            _dart.graphics.endFill();
            addChild(_dart);
         }
      }

      public function place(screenWidth:Number) : void
      {
         _screenWidth = screenWidth;
      }

      // Where the player is on the minimap's plane and which way he looks, as the game tells the maps.
      public function face(x:Number, y:Number, heading:Number) : void
      {
         _player = new Point(x,y);
         _heading = heading;
         turn();
      }

      // The dart to where he was, as the player stands now.
      private function turn() : void
      {
         if(_at != null)
         {
            _dart.rotation = (Math.atan2(_at.x - _player.x,_player.y - _at.y) + _heading) * 180 / Math.PI;
         }
      }

      // The room the line takes over its foot.
      public function get tall() : Number
      {
         return visible ? TextField(_texts[0]).height + GROUND_ABOVE : 0;
      }

      public function clear() : void
      {
         _span = MissionSpan.OVER;
         _fallen = [];
         _waiting = null;
         visible = false;
      }

      // An enemy's line and a waiting alarm go; a fall's line stays.
      public function clearEnemy() : void
      {
         _waiting = null;
         if(_fallen.length == 0)
         {
            clear();
         }
      }

      // The frame at `now`, its foot at `foot`; false once the line is gone.
      public function draw(now:int, foot:Number) : Boolean
      {
         if(_span.strength(now) <= 0 && _waiting != null)
         {
            var waited:Array = _waiting;
            _waiting = null;
            _fallen = [];
            tell(waited[0],waited[1],waited[2],waited[3],now);
         }
         var strength:Number = _span.strength(now);
         visible = strength > 0;
         if(!visible)
         {
            return false;
         }
         alpha = strength;
         var room:Number = _at != null ? DART_ROOM : 0;
         var wide:Number = room - WORD_GAP;
         for each(var text:TextField in _texts)
         {
            wide += text.width + WORD_GAP;
         }
         var left:Number = Math.round((_screenWidth - wide) / 2);
         var high:Number = TextField(_texts[0]).height;
         var top:Number = Math.round(foot - high);
         var x:Number = left + room;
         for each(text in _texts)
         {
            text.x = x;
            text.y = top;
            x += text.width + WORD_GAP;
         }
         _dart.x = left + DART_AT;
         _dart.y = top + high / 2 + 1;
         turn();
         _ground.cover(left - GROUND_SIDE,top - GROUND_ABOVE,wide + 2 * GROUND_SIDE,high + GROUND_ABOVE + GROUND_BELOW);
         return true;
      }
   }
}
