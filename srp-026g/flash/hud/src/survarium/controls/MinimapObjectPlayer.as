package survarium.controls
{
   import flash.display.DisplayObject;
   import flash.events.Event;
   import flash.filters.GlowFilter;
   import flash.geom.ColorTransform;
   import flash.geom.Rectangle;
   import flash.text.TextField;
   import flash.text.TextFieldAutoSize;
   import flash.text.TextFormat;
   import flash.utils.getTimer;
   import survarium.modes.FrozenPlaces;
   import survarium.modes.MarkedPlaces;

   public class MinimapObjectPlayer extends MinimapObject
   {

      // A name's text: the Tab list's name font (its rows' FixedTextPlayerName), smaller, white
      // with a dark edge; read once.
      public static const NAME_SIZE:int = 13;

      private static var _nameFormat:TextFormat;

      private static var _nameEmbedded:Boolean;

      protected var _type:int = -1;

      // The name over the icon (showName), made at its first name and kept with the icon.
      private var _label:TextField;
      private var _ring:CarryRing;
      private var _revealedMark:RevealedMark;

      // Freeze Tag: the glyph's own colour while the icon is drawn frozen (null: not frozen).
      private var _ownGlyph:ColorTransform = null;
      // The colour the icon is in instead (mark), NaN for its own.
      private var _mark:Number = NaN;

      // A slow blink of the glyph, one in BLINK_MS, never fainter than BLINK_LEAST.
      private static const BLINK_MS:Number = 1500;
      private static const BLINK_LEAST:Number = 0.3;
      private var _blinking:Boolean = false;

      public function MinimapObjectPlayer()
      {
         super();
         stop();
         addEventListener(Event.REMOVED,this.ceaseBlinking);
      }

      // An icon taken off its map blinks no longer (the map sets it again on one it keeps).
      private function ceaseBlinking(event:Event) : void
      {
         if(event.target == this)
         {
            this.blinking = false;
         }
      }

      // A frame of another class has another glyph: a frozen icon stays frozen.
      public function set type(value:int) : void
      {
         if(value == this._type)
         {
            return;
         }
         var mark:Number = this._mark;
         this.mark = NaN;
         gotoAndStop(value);
         _type = value;
         this.mark = mark;
      }

      // A frozen or fallen teammate (Minimap): the glyph and the name in that colour, as the squad's glyph
      // is green; NaN: the own colours back.
      public function set mark(colour:Number) : void
      {
         if(colour == this._mark || isNaN(colour) && isNaN(this._mark))
         {
            return;
         }
         var glyph:DisplayObject = this.glyph;
         if(glyph == null)
         {
            return;
         }
         if(this._ownGlyph == null)
         {
            _ownGlyph = glyph.transform.colorTransform;
         }
         _mark = colour;
         glyph.transform.colorTransform = isNaN(colour) ? this._ownGlyph : MarkedPlaces.tint(uint(colour));
         if(isNaN(colour))
         {
            _ownGlyph = null;
         }
         this.paintLabel();
      }

      // A fallen mate's dot: it blinks slowly, all icons in step.
      public function set blinking(value:Boolean) : void
      {
         if(value == this._blinking)
         {
            return;
         }
         _blinking = value;
         if(value)
         {
            addEventListener(Event.ENTER_FRAME,this.blink);
            return;
         }
         removeEventListener(Event.ENTER_FRAME,this.blink);
         this.fade(1);
      }

      // How strongly the glyph shows now (1 full).
      public function get glyphAlpha() : Number
      {
         var glyph:DisplayObject = this.glyph;
         return glyph == null ? 1 : glyph.alpha;
      }

      private function blink(event:Event) : void
      {
         var strength:Number = (1 + Math.cos(2 * Math.PI * (getTimer() % BLINK_MS) / BLINK_MS)) / 2;
         this.fade(BLINK_LEAST + (1 - BLINK_LEAST) * strength);
      }

      // The glyph and its shadow together: the dot fades towards the map and keeps its colour.
      private function fade(alpha:Number) : void
      {
         for(var i:int = 0; i < numChildren; i++)
         {
            var part:DisplayObject = getChildAt(i);
            if(part != null && part.name == "renderer")
            {
               part.alpha = alpha;
            }
         }
      }

      public function get frozen() : Boolean
      {
         return this._mark == FrozenPlaces.COLOR;
      }

      // The class's glyph: the upper of the frame's two parts named renderer (under it its shadow), the
      // one the squad's icons have in green.
      private function get glyph() : DisplayObject
      {
         var glyph:DisplayObject = null;
         for(var i:int = 0; i < numChildren; i++)
         {
            if(getChildAt(i).name == "renderer")
            {
               glyph = getChildAt(i);
            }
         }
         return glyph;
      }

      // Artifact Hunt: the carrier's dot in the artefact's light (CarryRing).
      public function set carrying(value:Boolean) : void
      {
         this._ring = CarryRing.update(this,this._ring,value);
      }

      public function get carrying() : Boolean
      {
         return this._ring != null && this._ring.parent == this;
      }

      // Freeze Tag: a revealed enemy's dot (Minimap: a team's last one fighting) marked red
      // (RevealedMark); his name, if shown, kept over the mark.
      public function set revealed(value:Boolean) : void
      {
         if(value == this.revealed)
         {
            return;
         }
         if(value)
         {
            this._revealedMark = new RevealedMark();
            addChildAt(this._revealedMark,0);
         }
         else
         {
            removeChild(this._revealedMark);
            this._revealedMark = null;
         }
         if(this._label && this._label.parent == this)
         {
            this.placeLabel();
         }
      }

      public function get revealed() : Boolean
      {
         return this._revealedMark != null && this._revealedMark.parent == this;
      }

      // The name centred just over what the icon draws (its name left out).
      private function placeLabel() : void
      {
         var icon:Rectangle = new Rectangle();
         for(var i:int = 0; i < numChildren; i++)
         {
            if(getChildAt(i) != this._label)
            {
               icon = icon.union(getChildAt(i).getBounds(this));
            }
         }
         this._label.x = -this._label.width / 2;
         this._label.y = icon.top - this._label.height + 2;
      }

      // The player's name centred over the icon; null shows none. Its text and place change only
      // when the name does.
      public function showName(name:String) : void
      {
         if(name == null)
         {
            if(this._label)
            {
               this._label.visible = false;
            }
            return;
         }
         if(!this._label)
         {
            _label = makeLabel();
            this.paintLabel();
         }
         if(this._label.text != name || this._label.parent != this)
         {
            if(this._label.parent == this)
            {
               removeChild(this._label);
            }
            this._label.text = name;
            this.placeLabel();
            addChild(this._label);
         }
         this._label.visible = true;
      }

      // The label's colour in its own format (a copy: each text set later takes it): the ice blue while
      // frozen, else the name's.
      private function paintLabel() : void
      {
         if(!this._label)
         {
            return;
         }
         var format:TextFormat = this._label.defaultTextFormat;
         format.color = isNaN(this._mark) ? this.nameColor : uint(this._mark);
         this._label.defaultTextFormat = format;
         this._label.textColor = uint(format.color);
      }

      // The name's colour: white; an enemy's red (PlayerRed), as the game's names over heads.
      protected function get nameColor() : uint
      {
         return 0xFFFFFF;
      }

      // The name shown over the icon, or null.
      public function get shownName() : String
      {
         return this._label && this._label.visible ? this._label.text : null;
      }

      private static function makeLabel() : TextField
      {
         var label:TextField = new TextField();
         if(!_nameFormat)
         {
            var source:TextField = new FixedTextPlayerName().textField;
            _nameFormat = source.length > 0 ? source.getTextFormat() : source.defaultTextFormat;
            _nameFormat.size = NAME_SIZE;
            _nameFormat.color = 0xFFFFFF;
            _nameFormat.align = "left";
            _nameEmbedded = source.embedFonts;
         }
         label.defaultTextFormat = _nameFormat;
         label.embedFonts = _nameEmbedded;
         label.selectable = false;
         label.mouseEnabled = false;
         label.multiline = false;
         label.wordWrap = false;
         label.autoSize = TextFieldAutoSize.LEFT;
         label.filters = [new GlowFilter(0,0.9,3,3,4)];
         return label;
      }
   }
}
