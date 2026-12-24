package survarium.mission
{
   import flash.display.Shape;
   import flash.display.Sprite;
   import flash.filters.DropShadowFilter;
   import flash.geom.Point;
   import flash.text.TextField;
   import survarium.data.LocalizationData;

   // What an enemy does, or that a mate has fallen, in one line over where the captions stand: a dart to where
   // he was, which turns as the player turns, his name (an enemy's in the kill list's red, a fallen mate's in
   // orange) and what he does in white. A large one (an alarm, a grenade, a mate down) is bigger and stays
   // longer, and a small one never takes its place.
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

      private var _letters:MissionLetters;
      private var _ground:MissionShade = new MissionShade();
      private var _dart:Shape = new Shape();
      private var _name:TextField;
      private var _words:TextField;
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
         }
         return null;
      }

      // `kind` is one of `words`'; `x` and `z`: where he is, in the world's metres. While a large one shows, a small
      // one is not told.
      public function tell(kind:String, name:String, x:Number, z:Number, now:int) : void
      {
         show(name,ENEMY_COLOUR,words(kind),kind == "alarm" || kind == "grenade",x,z,now);
      }

      // A mate has fallen at `x`, `z`.
      public function mateDown(name:String, x:Number, z:Number, now:int) : void
      {
         show(name,MissionFallen.COLOUR,"st_srp_hud_mate_down",true,x,z,now);
      }

      private function show(name:String, colour:uint, key:String, large:Boolean, x:Number, z:Number, now:int) : void
      {
         if(!large && _large && _span.strength(now) > 0)
         {
            return;
         }
         _large = large;
         _span = new MissionSpan(now + (large ? LARGE_MS : SMALL_MS));
         _at = new Point(x,-z);
         while(numChildren > 0)
         {
            removeChildAt(0);
         }
         var size:Number = large ? LARGE_SIZE : SMALL_SIZE;
         _name = _letters.field(size,colour);
         _name.text = name;
         _words = _letters.field(size,MissionLetters.WHITE);
         _words.text = LocalizationData.getName(key);
         var half:Number = large ? LARGE_DART : SMALL_DART;
         _dart.graphics.clear();
         _dart.graphics.beginFill(colour);
         _dart.graphics.moveTo(0,-half);
         _dart.graphics.lineTo(half * 0.8,half);
         _dart.graphics.lineTo(0,half * 0.44);
         _dart.graphics.lineTo(-half * 0.8,half);
         _dart.graphics.endFill();
         addChild(_ground);
         addChild(_name);
         addChild(_words);
         addChild(_dart);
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
         _dart.rotation = (Math.atan2(_at.x - _player.x,_player.y - _at.y) + _heading) * 180 / Math.PI;
      }

      public function clear() : void
      {
         _span = MissionSpan.OVER;
         visible = false;
      }

      // The frame at `now`, its foot at `foot`; false once the line is gone.
      public function draw(now:int, foot:Number) : Boolean
      {
         var strength:Number = _span.strength(now);
         visible = strength > 0;
         if(!visible)
         {
            return false;
         }
         alpha = strength;
         var wide:Number = DART_ROOM + _name.width + _words.width + WORD_GAP;
         var left:Number = Math.round((_screenWidth - wide) / 2);
         var top:Number = Math.round(foot - _name.height);
         _name.x = left + DART_ROOM;
         _words.x = _name.x + _name.width + WORD_GAP;
         _name.y = _words.y = top;
         _dart.x = left + DART_AT;
         _dart.y = top + _name.height / 2 + 1;
         turn();
         _ground.cover(left - GROUND_SIDE,top - GROUND_ABOVE,wide + 2 * GROUND_SIDE,
            _name.height + GROUND_ABOVE + GROUND_BELOW);
         return true;
      }
   }
}
