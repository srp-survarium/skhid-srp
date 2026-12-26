package survarium.mission
{
   import flash.display.Shape;
   import flash.display.Sprite;
   import flash.filters.DropShadowFilter;
   import flash.geom.Point;
   import flash.text.TextField;
   import survarium.data.LocalizationData;

   // One row of the line with the dart (MissionEnemy), with its own ground and its own dart.
   public class MissionEnemyRow extends Sprite
   {
      private static const ENEMY_COLOUR:uint = 0xF0505A;
      private static const LARGE_SIZE:Number = 32;
      private static const SMALL_SIZE:Number = 27;
      // The dart's place before the name, and its half length.
      private static const DART_ROOM:Number = 36;
      private static const DART_AT:Number = 12;
      private static const LARGE_DART:Number = 15;
      private static const SMALL_DART:Number = 12.5;
      // The mark of a floor above or below, before the dart.
      private static const MARK_HALF:Number = 7;
      private static const MARK_ROOM:Number = 20;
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
      private var _mark:Shape = null;
      // The line's texts from the left.
      private var _texts:Array = [];
      private var _at:Point = null;
      // What it shows, so that it is made anew only when that changes.
      private var _said:String = null;

      public function MissionEnemyRow(letters:MissionLetters)
      {
         _letters = letters;
         _ground.alpha = GROUND_ALPHA;
         _dart.name = "dart";
         _dart.filters = [shadow()];
         visible = false;
      }

      public function show(claim:MissionClaim) : void
      {
         _at = claim.at;
         var down:Boolean = claim.kind == "down";
         var parts:Array = down ? fallWords(claim.who.map(function(mate:Object, i:int, all:Array) : String
         {
            return mate.name;
         })) : [[claim.name,ENEMY_COLOUR],[claim.words.length > 0 ? claim.words : ownWords(claim.kind),MissionLetters.WHITE]];
         var large:Boolean = down || MissionRanks.large(claim.kind);
         var said:String = [parts.join("|"),large,claim.height,_at == null].join("|");
         if(said == _said)
         {
            return;
         }
         _said = said;
         build(parts,large,down ? MissionFallen.COLOUR : ENEMY_COLOUR,claim.height);
      }

      private static function shadow() : DropShadowFilter
      {
         return new DropShadowFilter(2,90,0,0.7,4,4,1);
      }

      // What the panel itself says of a kind.
      private static function ownWords(kind:String) : String
      {
         var own:String = kind == "breaking" ? "attacking" : kind == "calling" ? "calling-help" : kind;
         return LocalizationData.getName(MissionEnemy.words(own));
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

      private function build(parts:Array, large:Boolean, dartColour:uint, height:int) : void
      {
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
         // Made anew: a shape with a filter keeps its old picture where only what is drawn within its box changes.
         _mark = null;
         if(height != 0)
         {
            _mark = new Shape();
            _mark.filters = [shadow()];
            // a chevron that points up or down
            _mark.graphics.beginFill(MissionLetters.WHITE);
            _mark.graphics.moveTo(0,-MARK_HALF * height);
            _mark.graphics.lineTo(MARK_HALF,MARK_HALF * height * 0.4);
            _mark.graphics.lineTo(MARK_HALF,MARK_HALF * height);
            _mark.graphics.lineTo(0,0);
            _mark.graphics.lineTo(-MARK_HALF,MARK_HALF * height);
            _mark.graphics.lineTo(-MARK_HALF,MARK_HALF * height * 0.4);
            _mark.graphics.endFill();
            addChild(_mark);
         }
         if(_at != null)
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

      // In the middle of the screen with its foot at `foot`; gives where a row over it has its foot.
      public function lay(screenWidth:Number, foot:Number) : Number
      {
         var room:Number = _at != null ? DART_ROOM : 0;
         var mark:Number = _mark != null ? MARK_ROOM : 0;
         var wide:Number = mark + room - WORD_GAP;
         for each(var text:TextField in _texts)
         {
            wide += text.width + WORD_GAP;
         }
         var left:Number = Math.round((screenWidth - wide) / 2);
         var high:Number = TextField(_texts[0]).height;
         var top:Number = Math.round(foot - high);
         var x:Number = left + mark + room;
         for each(text in _texts)
         {
            text.x = x;
            text.y = top;
            x += text.width + WORD_GAP;
         }
         _dart.x = left + mark + DART_AT;
         _dart.y = top + high / 2 + 1;
         if(_mark != null)
         {
            _mark.x = left + MARK_HALF;
            _mark.y = _dart.y;
         }
         _ground.cover(left - GROUND_SIDE,top - GROUND_ABOVE,wide + 2 * GROUND_SIDE,high + GROUND_ABOVE + GROUND_BELOW);
         return top - GROUND_ABOVE;
      }

      // The dart to the place, as the player stands now.
      public function turn(player:Point, heading:Number) : void
      {
         if(_at != null)
         {
            _dart.rotation = (Math.atan2(_at.x - player.x,player.y - _at.y) + heading) * 180 / Math.PI;
         }
      }
   }
}
