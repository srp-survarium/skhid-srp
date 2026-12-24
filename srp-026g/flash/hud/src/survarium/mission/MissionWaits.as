package survarium.mission
{
   import flash.display.Shape;
   import flash.display.Sprite;
   import flash.text.TextField;
   import flash.text.TextFormatAlign;
   import survarium.data.LocalizationData;

   // The row under the minimap while a friend waits by a player's word, or comes by one: two bars or two darts,
   // "Hawk waits." and small who told him; under it, while the player can call him, the call key's line with a
   // thin bar that fills while the key is held.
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
      private static const GROUND_LEFT:Number = 170;
      private static const GROUND_RIGHT:Number = 180;
      private static const GROUND_ABOVE:Number = 20;
      private static const GROUND_MORE:Number = 40;
      private static const GROUND_ALPHA:Number = 0.85;
      // The key's line under the row, and its key on a dark cap.
      private static const KEY_LINE:Number = 31;
      private static const KEY_SIZE:Number = 20;
      private static const KEY_GROUND:uint = 0x0A0E0E;
      private static const KEY_ALPHA:Number = 0.82;
      private static const KEY_HIGH:Number = 27;
      private static const KEY_GROUND_MORE:Number = 71;
      private static const BAR_HIGH:Number = 3;

      private var _letters:MissionLetters;
      private var _ground:MissionShade = new MissionShade();
      private var _sign:Shape = new Shape();
      private var _caps:Shape = new Shape();
      private var _bar:Shape = new Shape();
      // The key's line: whether it may show, and how much of the hold is done, 0 to 1.
      private var _keyLine:Boolean = false;
      private var _held:Number = 0;
      // Where the key's line starts and ends.
      private var _lineEnd:Number = 0;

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
      // `keyLine`: the call key's line stands under the row.
      public function tell(comes:Boolean, name:String, by:String, keyLine:Boolean) : void
      {
         clear();
         _keyLine = keyLine;
         addChild(_ground);
         drawSign(comes);
         addChild(_sign);
         var line:TextField = field(MissionLetters.WHITE,TEXT_AT);
         line.text = LocalizationData.getName(comes ? "st_srp_hud_friend_coming" : "st_srp_hud_friend_waits")
            .replace("%1$s",_letters.cut(name,SIZE,NAME_WIDEST));
         var end:Number = line.x + line.width;
         if(by == null || by.length > 0)
         {
            var told:TextField = field(MissionLetters.SOFT,end + PART_GAP);
            told.text = LocalizationData.getName(comes ? "st_srp_hud_friend_called_by" : "st_srp_hud_friend_told_by");
            var who:TextField = field(by == null ? MissionLetters.WHITE : MissionLetters.MATE,told.x + told.width);
            who.text = by == null ? LocalizationData.getName("st_srp_hud_friend_you") : _letters.cut(by,SIZE,NAME_WIDEST);
            end = who.x + who.width;
         }
         if(keyLine)
         {
            _lineEnd = callLine();
            end = Math.max(end,_lineEnd);
            addChild(_bar);
            drawBar();
         }
         _ground.cover(-GROUND_LEFT,-GROUND_ABOVE,GROUND_LEFT + end + GROUND_RIGHT,
            line.height + (keyLine ? KEY_GROUND_MORE : GROUND_MORE));
         visible = true;
      }

      // How much of the call key's hold is done, 0 to 1.
      public function set held(part:Number) : void
      {
         _held = Math.max(0,Math.min(1,part));
         if(_keyLine)
         {
            drawBar();
         }
      }

      public function clear() : void
      {
         while(numChildren > 0)
         {
            removeChildAt(0);
         }
         visible = false;
         _keyLine = false;
         _held = 0;
      }

      // "Hold [B] to call him", or that the key is not set; gives where it ends.
      private function callLine() : Number
      {
         var key:String = LocalizationData.getName("st_srp_hud_call_key");
         if(key == LocalizationData.getName("st_srp_hud_key_unbound"))
         {
            return keyWord(LocalizationData.getName("st_srp_hud_call_unbound"),TEXT_AT);
         }
         var words:Array = LocalizationData.getName("st_srp_hud_call_hold").split("%1$s");
         _caps.graphics.clear();
         addChild(_caps);
         var at:Number = TEXT_AT;
         if(words[0].length > 0)
         {
            at = keyWord(words[0],at) + 4;
         }
         at += 5;
         var cap:TextField = field(MissionLetters.WHITE,at,KEY_SIZE);
         cap.text = key;
         cap.y = KEY_LINE;
         _caps.graphics.beginFill(KEY_GROUND,KEY_ALPHA);
         _caps.graphics.drawRect(Math.round(at - 5),KEY_LINE + 1,cap.width + 10,KEY_HIGH);
         _caps.graphics.endFill();
         at += cap.width + 13;
         return words.length > 1 && words[1].length > 0 ? keyWord(words[1],at) : at - 13;
      }

      // A part of the key's line from `at`, without the spaces around the key; gives where it ends.
      private function keyWord(words:String, at:Number) : Number
      {
         var made:TextField = field(MissionLetters.SOFT,at,KEY_SIZE);
         made.text = words.replace(/^ +| +$/g,"");
         made.y = KEY_LINE;
         return made.x + made.width;
      }

      private function drawBar() : void
      {
         _bar.graphics.clear();
         if(_held <= 0)
         {
            return;
         }
         var y:Number = KEY_LINE + KEY_HIGH + 4;
         _bar.graphics.beginFill(0xFFFFFF,0.22);
         _bar.graphics.drawRect(TEXT_AT,y,Math.round(_lineEnd - TEXT_AT),BAR_HIGH);
         _bar.graphics.endFill();
         _bar.graphics.beginFill(0xFFFFFF,1);
         _bar.graphics.drawRect(TEXT_AT,y,Math.round((_lineEnd - TEXT_AT) * _held),BAR_HIGH);
         _bar.graphics.endFill();
      }

      private function field(colour:uint, at:Number, size:Number = SIZE) : TextField
      {
         var made:TextField = _letters.field(size,colour,TextFormatAlign.LEFT);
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
