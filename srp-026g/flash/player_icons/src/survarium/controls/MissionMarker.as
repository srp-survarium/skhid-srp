package survarium.controls
{
   import flash.display.Bitmap;
   import flash.display.PixelSnapping;
   import flash.display.Sprite;
   import flash.filters.DropShadowFilter;
   import flash.filters.GlowFilter;
   import flash.geom.Point;
   import flash.geom.Rectangle;
   import flash.text.TextField;
   import flash.text.TextFieldAutoSize;
   import flash.text.TextFormat;

   // A mission's pin in the world (docs/notes/mission_panel.md): the minimaps' pin with its foot at the
   // place, under it how far that is and what it is called. The goal's is yellow and has no label; one that
   // an author asked for beside it is white. HUDIconLayer.mission_pin places it, and MissionArrangement moves
   // its words out of the way of others.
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
      // A text field's room above and below its letters.
      private static const INSIDE:Number = 3;

      // The pin's picture, its foot at 0, 0.
      private var _pin:Sprite;
      private var _far:TextField;
      private var _label:TextField;
      private var _unit:String = "";
      private var _moved:Point = new Point();

      public function MissionMarker(isGoal:Boolean)
      {
         _pin = pinOf(isGoal ? new MissionWorldPin() : new MissionWorldMark());
         _far = letters(TEXT_SIZE,0xFFFFFF);
         _far.y = TEXT_TOP;
         _label = letters(LABEL_SIZE,0xFFFFFF);
         _label.y = LABEL_TOP;
         visible = false;
         addChild(_pin);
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

      // What the pin is called; "" for none.
      public function set label(value:String) : void
      {
         _label.text = value;
         _label.x = -_label.width / 2 + _moved.x;
      }

      // The word for metres in the player's language.
      public function set unit(value:String) : void
      {
         _unit = value;
      }

      // `x`, `y`: the place on the screen in pixels.
      public function show(x:Number, y:Number, metres:uint) : void
      {
         var far:String = metres + " " + _unit;
         if(_far.text != far)
         {
            _far.text = far;
            _far.x = -_far.width / 2 + _moved.x;
         }
         this.x = x;
         this.y = y;
         visible = true;
      }

      public function hide() : void
      {
         visible = false;
      }

      // The words away while something is over the world (the Tab sheet), or back; the picture stays.
      public function set covered(value:Boolean) : void
      {
         _far.visible = _label.visible = !value;
      }

      // The picture's box in the parent's coordinates.
      public function get picture() : Rectangle
      {
         var box:Rectangle = _pin.getBounds(this);
         box.offset(x,y);
         return box;
      }

      // The box of the distance and the name as they stand with nothing in the way, in the parent's coordinates.
      public function get words() : Rectangle
      {
         var named:Boolean = _label.text.length > 0;
         var wide:Number = Math.max(_far.textWidth,named ? _label.textWidth : 0) + 4;
         var top:Number = TEXT_TOP + INSIDE;
         var foot:Number = named ? LABEL_TOP + _label.height - INSIDE : TEXT_TOP + _far.height - INSIDE;
         return new Rectangle(x - wide / 2,y + top,wide,foot - top);
      }

      // Both lines, moved together from where they stand with nothing in the way.
      public function moveWords(dx:Number, dy:Number, shown:Number) : void
      {
         _moved.x = dx;
         _moved.y = dy;
         _far.x = -_far.width / 2 + dx;
         _far.y = TEXT_TOP + dy;
         _label.x = -_label.width / 2 + dx;
         _label.y = LABEL_TOP + dy;
         _far.alpha = _label.alpha = shown;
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
