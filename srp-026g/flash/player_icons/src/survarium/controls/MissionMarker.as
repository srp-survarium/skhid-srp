package survarium.controls
{
   import flash.display.Bitmap;
   import flash.display.PixelSnapping;
   import flash.display.Sprite;
   import flash.filters.DropShadowFilter;
   import flash.filters.GlowFilter;
   import flash.events.Event;
   import flash.geom.ColorTransform;
   import flash.text.TextField;
   import flash.text.TextFieldAutoSize;
   import flash.text.TextFormat;
   import flash.utils.getTimer;

   // A mission's pin in the world (docs/notes/mission_panel.md): the minimaps' pin with its foot at the
   // place, under it how far that is and what it is called. The goal's is yellow and has no label; those
   // beside it are white. One at a thing at which a man works is red, larger, and pulses.
   // HUDIconLayer.mission_pin places it.
   public class MissionMarker extends Sprite
   {
      // The goal's and the eight that a mission can set beside it (mission::story::MOST_PINS).
      public static const SLOTS:int = 9;
      // The pin's picture is so many times as large as the pin on the screen, for screens larger than
      // 1080 lines.
      private static const PICTURE_SCALE:Number = 4;
      // The foot's middle in the picture, from its lower edge.
      private static const FOOT:Number = 28;

      private static const TEXT_TOP:Number = 12;
      private static const TEXT_SIZE:Number = 20;
      private static const LABEL_TOP:Number = 36;
      private static const LABEL_SIZE:Number = 17;

      // A worked pin is so much larger, and its pulse so much more at its widest, once in so many
      // milliseconds (MissionMapWorkedPin's).
      private static const LARGER:Number = 1.3;
      private static const SWELL:Number = 0.25;
      private static const PERIOD_MS:Number = 800;

      // The pin's picture as it is, and in red for while a man works; both stand with their foot at 0, 0.
      private var _calm:Sprite;
      private var _worked:Sprite;
      private var _far:TextField;
      private var _label:TextField;
      private var _unit:String = "";

      public function MissionMarker(isGoal:Boolean)
      {
         _calm = pinOf(isGoal ? new MissionWorldPin() : new MissionWorldMark());
         _worked = pinOf(new MissionWorldMark());
         _worked.transform.colorTransform = new ColorTransform(1,0.38,0.42);
         _worked.visible = false;
         _far = letters(TEXT_SIZE,0xFFFFFF);
         _far.y = TEXT_TOP;
         _label = letters(LABEL_SIZE,0xFFFFFF);
         _label.y = LABEL_TOP;
         visible = false;
         addChild(_calm);
         addChild(_worked);
         addChild(_far);
         addChild(_label);
      }

      private static function pinOf(picture:*) : Sprite
      {
         var pin:Bitmap = new Bitmap(picture,PixelSnapping.NEVER,true);
         pin.scaleX = pin.scaleY = 1 / PICTURE_SCALE;
         pin.x = -pin.width / 2;
         pin.y = FOOT / PICTURE_SCALE - pin.height;
         var holder:Sprite = new Sprite();
         holder.addChild(pin);
         return holder;
      }

      // Whether a man works at the thing under the pin.
      private function set worked(value:Boolean) : void
      {
         if(value == _worked.visible)
         {
            return;
         }
         _worked.visible = value;
         _calm.visible = !value;
         if(value)
         {
            addEventListener(Event.ENTER_FRAME,pulse);
            pulse();
         }
         else
         {
            removeEventListener(Event.ENTER_FRAME,pulse);
         }
      }

      private function pulse(event:Event = null) : void
      {
         var wave:Number = 0.5 - 0.5 * Math.cos(getTimer() / PERIOD_MS * 2 * Math.PI);
         _worked.scaleX = _worked.scaleY = LARGER * (1 + SWELL * wave);
      }

      // What the pin is called; "" for none.
      public function set label(value:String) : void
      {
         _label.text = value;
         _label.x = -_label.width / 2;
      }

      // The word for metres in the player's language.
      public function set unit(value:String) : void
      {
         _unit = value;
      }

      // `x`, `y`: the place on the screen in pixels.
      public function show(x:Number, y:Number, metres:uint, isWorked:Boolean) : void
      {
         worked = isWorked;
         var far:String = metres + " " + _unit;
         if(_far.text != far)
         {
            _far.text = far;
            _far.x = -_far.width / 2;
         }
         this.x = x;
         this.y = y;
         visible = true;
      }

      public function hide() : void
      {
         worked = false;
         visible = false;
      }

      // A text in the letters of the markers' labels, with the panel's dark edge.
      internal static function letters(size:Number, colour:uint) : TextField
      {
         var source:TextField = new MarkerLabel().textField;
         var format:TextFormat = source.getTextFormat();
         var made:TextField = new TextField();
         format.size = size;
         format.color = colour;
         format.align = "center";
         made.defaultTextFormat = format;
         made.embedFonts = source.embedFonts;
         made.selectable = made.mouseEnabled = false;
         made.autoSize = TextFieldAutoSize.LEFT;
         made.filters = edge();
         return made;
      }

      // The panel's dark edge, under its letters and its signs.
      internal static function edge() : Array
      {
         return [new GlowFilter(0,0.75,3,3,1.6,2),new DropShadowFilter(2,90,0,0.55,4,4,1)];
      }
   }
}
