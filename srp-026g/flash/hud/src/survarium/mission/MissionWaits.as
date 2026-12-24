package survarium.mission
{
   import flash.display.Shape;
   import flash.display.Sprite;
   import flash.text.TextField;
   import flash.text.TextFormatAlign;
   import survarium.data.LocalizationData;

   // The row under the minimap while a friend waits by a player's word, or comes by one: two bars or two darts,
   // "Hawk waits." and small who told him.
   public class MissionWaits extends Sprite
   {
      private static const LEFT:Number = 76;
      // Under a minimap at the top; where that does not stand, in the corner.
      private static const UNDER_MAP:Number = 248;
      private static const CORNER:Number = 56;
      private static const SIZE:Number = 21;
      private static const SIGN_HIGH:Number = 14;
      private static const SIGN_AT:Number = 8;
      private static const TEXT_AT:Number = 20;
      private static const PART_GAP:Number = 3;
      private static const NAME_WIDEST:Number = 260;
      // A squad mate's green, as their names have it.
      private static const MATE_COLOUR:uint = 0x8FDC4A;
      private static const GROUND_LEFT:Number = 170;
      private static const GROUND_RIGHT:Number = 180;
      private static const GROUND_ABOVE:Number = 20;
      private static const GROUND_MORE:Number = 40;
      private static const GROUND_ALPHA:Number = 0.85;

      private var _letters:MissionLetters;
      private var _ground:MissionShade = new MissionShade();
      private var _sign:Shape = new Shape();
      private var _top:Number = CORNER;

      public function MissionWaits(letters:MissionLetters)
      {
         _letters = letters;
         _ground.alpha = GROUND_ALPHA;
         _sign.filters = MissionLetters.edge();
         x = LEFT;
         y = CORNER;
         visible = false;
      }

      // Whether the minimap stands at the top, over the row.
      public function set underMap(value:Boolean) : void
      {
         y = value ? UNDER_MAP : CORNER;
      }

      // The friend `name` waits, or `comes`; `by`: who told him, "" where that is not known, null: the player himself.
      public function tell(comes:Boolean, name:String, by:String) : void
      {
         clear();
         addChild(_ground);
         drawSign(comes);
         addChild(_sign);
         var line:TextField = field(MissionLetters.WHITE,TEXT_AT);
         MissionLetters.named(line,LocalizationData.getName(comes ? "st_srp_hud_friend_coming" : "st_srp_hud_friend_waits"),
            name,NAME_WIDEST);
         var end:Number = line.x + line.width;
         if(by == null || by.length > 0)
         {
            var told:TextField = field(MissionLetters.SOFT,end + PART_GAP);
            told.text = LocalizationData.getName(comes ? "st_srp_hud_friend_called_by" : "st_srp_hud_friend_told_by");
            var who:TextField = field(by == null ? MissionLetters.WHITE : MATE_COLOUR,told.x + told.width);
            MissionLetters.named(who,"%1$s",by == null ? LocalizationData.getName("st_srp_hud_friend_you") : by,NAME_WIDEST);
            end = who.x + who.width;
         }
         _ground.cover(-GROUND_LEFT,-GROUND_ABOVE,GROUND_LEFT + end + GROUND_RIGHT,line.height + GROUND_MORE);
         visible = true;
      }

      public function clear() : void
      {
         while(numChildren > 0)
         {
            removeChildAt(0);
         }
         visible = false;
      }

      private function field(colour:uint, at:Number) : TextField
      {
         var made:TextField = _letters.field(SIZE,colour,TextFormatAlign.LEFT);
         made.x = Math.round(at);
         addChild(made);
         return made;
      }

      // Two upright bars, or two darts to the right.
      private function drawSign(comes:Boolean) : void
      {
         _sign.y = SIGN_AT;
         _sign.graphics.clear();
         _sign.graphics.beginFill(MissionLetters.WHITE);
         for(var i:int = 0; i < 2; i++)
         {
            var from:Number = i * SIGN_HIGH / 2;
            if(comes)
            {
               _sign.graphics.moveTo(from,0);
               _sign.graphics.lineTo(from + SIGN_HIGH * 0.46,SIGN_HIGH / 2);
               _sign.graphics.lineTo(from,SIGN_HIGH);
               _sign.graphics.lineTo(from,0);
            }
            else
            {
               _sign.graphics.drawRect(i * SIGN_HIGH * 0.52,0,SIGN_HIGH * 0.26,SIGN_HIGH);
            }
         }
         _sign.graphics.endFill();
      }
   }
}
