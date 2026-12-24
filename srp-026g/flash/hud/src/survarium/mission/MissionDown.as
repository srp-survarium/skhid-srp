package survarium.mission
{
   import flash.display.Shape;
   import flash.display.Sprite;
   import flash.text.TextField;
   import survarium.data.LocalizationData;

   // The player's own words while he lies fallen, where captions stand: his seconds with a thin bar that
   // runs down and the key that gives up, with a bar while he holds it; while somebody helps him his name
   // stands over it. When the seconds are over while he is helped, what stands says that he dies if the help
   // stops. After the fight's end no clock runs: only who helps him stands.
   public class MissionDown extends Sprite
   {
      // How long a fallen player has (the mission's rule, crates/mission-rule): the whole of the bar.
      private static const LIES_MS:int = 30000;
      // The game's value for a player who lies and whom nothing kills any more.
      private static const NO_CLOCK:int = -2;

      private static const TIME_SIZE:Number = 33;
      private static const KEYS_SIZE:Number = 20;
      private static const HELPER_SIZE:Number = 25;
      private static const HELPER_COLOUR:uint = 0x8FDC4A;
      private static const KEYS_COLOUR:uint = 0xC6CCC9;
      private static const BAR_WIDE:Number = 300;
      private static const KEY_GROUND:uint = 0x0A0E0E;
      private static const KEY_ALPHA:Number = 0.82;
      private static const KEY_HIGH:Number = 27;
      private static const NAME_WIDEST:Number = 640;
      private static const GROUND_ALPHA:Number = 0.7;

      private var _letters:MissionLetters;
      private var _ground:MissionShade = new MissionShade();
      private var _bars:Shape = new Shape();
      private var _caps:Shape = new Shape();
      private var _time:TextField;
      private var _helper:TextField;
      private var _before:TextField;
      private var _key:TextField;
      private var _after:TextField;
      private var _lies:Boolean = false;
      // When he dies by his seconds (the hud's clock, ms), NaN while none run.
      private var _until:Number = NaN;
      private var _helpedBy:String = "";
      private var _givingUp:Number = 0;
      private var _top:Number = 0;
      // What the words and the bars were drawn for, so that they are drawn only on a change.
      private var _laid:String = "";
      private var _barred:String = "";

      public function MissionDown(letters:MissionLetters)
      {
         _letters = letters;
         _ground.alpha = GROUND_ALPHA;
         _time = letters.field(TIME_SIZE,MissionLetters.WHITE);
         _helper = letters.field(HELPER_SIZE,HELPER_COLOUR);
         _before = letters.field(KEYS_SIZE,KEYS_COLOUR);
         _key = letters.field(KEYS_SIZE,MissionLetters.WHITE);
         _after = letters.field(KEYS_SIZE,KEYS_COLOUR);
         addChild(_ground);
         addChild(_bars);
         addChild(_caps);
         addChild(_time);
         addChild(_helper);
         addChild(_before);
         addChild(_key);
         addChild(_after);
         visible = false;
      }

      public function get lies() : Boolean
      {
         return _lies;
      }

      // He has `ms` left; NO_CLOCK: he lies and no clock runs; any other value below 0: he does not lie.
      public function tell(ms:int, now:int) : void
      {
         _lies = ms >= 0 || ms == NO_CLOCK;
         _until = ms >= 0 ? now + ms : NaN;
         _laid = "";
         if(!_lies)
         {
            _helpedBy = "";
            _givingUp = 0;
            visible = false;
         }
      }

      // The name of who helps him, "" for nobody.
      public function set helpedBy(name:String) : void
      {
         _helpedBy = name;
      }

      // How much of the key's hold is done, 0 to 1.
      public function set givingUp(part:Number) : void
      {
         _givingUp = Math.max(0,Math.min(1,part));
      }

      // Where what stands over these words has its foot.
      public function get top() : Number
      {
         return _top;
      }

      // The frame at `now` on a screen `width` wide, the foot of the words at `foot`; false while nothing of it shows.
      public function draw(now:int, width:Number, foot:Number) : Boolean
      {
         var clock:Boolean = !isNaN(_until);
         visible = _lies && (clock || _helpedBy.length > 0);
         if(!visible)
         {
            return false;
         }
         var left:Number = clock ? Math.max(0,_until - now) : 0;
         var over:Boolean = clock && left == 0 && _helpedBy.length > 0;
         var key:String = [clock,over,Math.ceil(left / 1000),_helpedBy,_givingUp > 0,width,foot].join("|");
         if(key != _laid)
         {
            _laid = key;
            _barred = "";
            lay(clock,over,left,width / 2,foot);
         }
         if(clock)
         {
            bars(over ? 0 : Math.min(1,left / LIES_MS),width / 2,foot);
         }
         return true;
      }

      // The words and their ground, centred on `middle`.
      private function lay(clock:Boolean, over:Boolean, left:Number, middle:Number, foot:Number) : void
      {
         _bars.graphics.clear();
         _caps.graphics.clear();
         _time.visible = _before.visible = _key.visible = _after.visible = clock;
         var keys:Number = 0;
         _top = foot - 30;
         if(clock)
         {
            keys = keyRow(middle,foot - 30);
            var y:Number = foot - 30 - 14;
            if(over)
            {
               y += 6;
               _time.text = LocalizationData.getName("st_srp_hud_down_help_stops");
            }
            else
            {
               _time.text = LocalizationData.format("st_srp_hud_down",Math.ceil(left / 1000));
            }
            MissionLetters.centre(_time,middle);
            _time.y = Math.round(y - _time.height - 2);
            _top = _time.y;
         }
         else
         {
            _top = foot;
         }
         _helper.visible = _helpedBy.length > 0;
         if(_helper.visible)
         {
            MissionLetters.named(_helper,LocalizationData.getName("st_srp_hud_down_helping"),_helpedBy,NAME_WIDEST);
            MissionLetters.centre(_helper,middle);
            _helper.y = Math.round(_top - _helper.height + 4);
            _top = _helper.y;
         }
         var half:Number = Math.max(clock ? BAR_WIDE : 0,keys,clock ? _time.width : 0,
            _helper.visible ? _helper.width : 0) / 2 + 34;
         var side:Number = Math.max(370,half + 130);
         _ground.cover(middle - side,_top - 18,2 * side,foot - _top + 40);
      }

      // The bar of the seconds, `rest` of it left, and the bar of the key's hold.
      private function bars(rest:Number, middle:Number, foot:Number) : void
      {
         var keys:Number = _after.x + _after.width - _before.x;
         var key:String = [Math.round(BAR_WIDE * rest),Math.round(keys * _givingUp)].join("|");
         if(key == _barred)
         {
            return;
         }
         _barred = key;
         _bars.graphics.clear();
         if(_givingUp > 0)
         {
            bar(middle - keys / 2,foot + 3,keys,_givingUp);
         }
         if(rest > 0)
         {
            bar(middle - BAR_WIDE / 2,foot - 30 - 14,BAR_WIDE,rest);
         }
      }

      // The key that gives up between the words around it, centred on `middle`; its width.
      private function keyRow(middle:Number, y:Number) : Number
      {
         var words:Array = LocalizationData.getName("st_srp_hud_down_give_up").split("%1$s");
         _before.text = words[0];
         _key.text = LocalizationData.getName("st_srp_hud_down_give_up_key");
         _after.text = words.length > 1 ? words[1] : "";
         var wide:Number = _before.width + _key.width + _after.width + 4 + 20 + 4;
         var x:Number = middle - wide / 2;
         _before.x = Math.round(x);
         x += _before.width + 4 + 8;
         _caps.graphics.beginFill(KEY_GROUND,KEY_ALPHA);
         _caps.graphics.drawRect(Math.round(x - 5),Math.round(y + 2),_key.width + 10,KEY_HIGH);
         _caps.graphics.endFill();
         _key.x = Math.round(x);
         x += _key.width + 12;
         _after.x = Math.round(x);
         _before.y = _key.y = _after.y = Math.round(y + 1);
         return wide;
      }

      // A thin bar, `part` of it filled.
      private function bar(x:Number, y:Number, wide:Number, part:Number) : void
      {
         _bars.graphics.beginFill(0xFFFFFF,0.22);
         _bars.graphics.drawRect(Math.round(x),Math.round(y),Math.round(wide),3);
         _bars.graphics.endFill();
         _bars.graphics.beginFill(0xFFFFFF,1);
         _bars.graphics.drawRect(Math.round(x),Math.round(y),Math.round(wide * part),3);
         _bars.graphics.endFill();
      }
   }
}
