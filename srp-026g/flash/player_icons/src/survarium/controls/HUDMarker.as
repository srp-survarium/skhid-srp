package survarium.controls
{
   import flash.display.DisplayObject;
   import flash.display.MovieClip;
   import flash.display.Shape;
   import flash.events.Event;
   import flash.events.TimerEvent;
   import flash.geom.ColorTransform;
   import flash.geom.Point;
   import flash.geom.Rectangle;
   import flash.text.TextField;
   import flash.text.TextFieldAutoSize;
   import flash.text.TextFormat;
   import flash.utils.Timer;
   import scaleform.clik.controls.Label;
   
   public class HUDMarker extends MovieClip
   {
      
      protected static var _labelClass:Class;
      
      protected static var _labelShift:int = 5;
      
      public var textField:TextField;
      
      public var icon:MovieClip;
      
      public var icon_box:MovieClip;
      
      public var baseScale:Number;
      
      public var team:uint;
      
      public var kind:uint;
      
      protected var _tm:Timer = new Timer(500,1);
      
      protected var _visibleTarget:Boolean = false;
      
      protected var _labelRenderer:Label;

      // Freeze Tag (patch 160, docs/notes/freeze-tag.md): a frozen player's name and arrow are drawn in
      // ice blue (the hud movie's FrozenPlaces.COLOR, the same value). Every colour the movie or the game
      // gives them is kept as their own and comes back on thaw; a name set while frozen stays blue (the
      // names are plain text: .text).
      public static const FROZEN_COLOR:uint = 0x66C2FF;

      protected var _nameColor:uint;

      // The arrow's colour the game gives (render_name's rgb, set_player_color), null before any: the
      // movie's own (its parts have none).
      protected var _iconColour:ColorTransform = null;

      protected var _frozen:Boolean = false;

      // The game's type of a player's marker is his kit's: the three frames are an arrow, a diamond and a square.
      // A mission's man always carries the arrow: his kit is his body's, and says nothing of him.
      private var _type:uint = 0;
      private var _missionMan:Boolean = false;

      // The game draws a marker 1 to 3 times its size by the distance (place_object_icon), in screen pixels. What a
      // mission adds over a name is sized by that name's own field, so it keeps the name's size on the screen.
      // These are so many of the field's font sizes.

      // In place of the name's thin tag the name in the panel's letters: always shown, a mission's named friend (the
      // game's mission_friends) in white and a mate of the squad who lies fallen (mission_mate) with his seconds in
      // the fallen's orange (the hud movie's MissionFallen.COLOUR, the same value); shown when the game shows a name,
      // a mission's named neutral (neither enemy nor mate) in light blue. The arrow is in the tag's colour. Null for
      // anybody else.
      public static const FALLEN_COLOR:uint = 0xFF9A3C;
      private static const NAMED_COLOR:uint = 0xFFFFFF;
      private static const NEUTRAL_COLOR:uint = 0x9CCBF2;
      // A friend's name stands a little smaller than a fallen mate's calls, which is the name's size (the approved
      // pictures: 22 to 25).
      private static const NAMED_SIZE:Number = 0.88;
      private static const TAG_WIDEST:Number = 10;
      private var _tag:TextField = null;
      private var _named:Boolean = false;
      private var _neutral:Boolean = false;
      // Whether a named friend's name is to stand: he was left behind, or he is near and the player looks at him.
      private var _behind:Boolean = false;
      private var _near:Boolean = false;
      // How far the name is moved out of the way of others (MissionArrangement), in the marker's coordinates, and
      // where the game's own name field stands with nothing in the way.
      private var _moved:Point = new Point();
      // Whether the name is hidden by being moved or covered (its own alpha, not the game's).
      private var _faded:Boolean = false;
      // All the arrow has reached as it moves, in the marker's coordinates, since its type was set.
      private var _swing:Rectangle = null;
      private var _fieldHome:Point = null;
      // The fallen's seconds left, below 0 while he does not lie, and the word for seconds.
      private var _seconds:int = -1;
      private var _secondsUnit:String = "";
      // A friend who waits by a player's word has two upright bars over their name, the sign of the hud's row, in
      // white with the panel's dark edge.
      private static const BARS_HIGH:Number = 0.7;
      private static const BAR_WIDE:Number = 0.2;
      private static const BAR_GAP:Number = 0.24;
      private var _bars:Shape = null;
      private var _waits:Boolean = false;
      // The game's carrier mark (modifier_visible, set_player_icon_container): a battery's carrier in
      // the game's modes, the artefact's in Artifact Hunt (artefactCarry).
      protected var _carrying:Boolean = false;

      // Artifact Hunt (HUDIconLayer.carriersShown): the mark is the artefact's (ArtefactMark), not
      // the battery's box.
      protected var _artefactCarry:Boolean = false;

      protected var _artefactMark:ArtefactMark;
      
      public function HUDMarker()
      {
         super();
         if(this.textField)
         {
            this._nameColor = this.textField.textColor;
         }
         if(this.icon_box)
         {
            this.icon_box.visible = false;
         }
         if(this.icon && this.icon.glow)
         {
            this.icon.glow.visible = false;
         }
      }
      
      public static function setLabelRendererClass(value:Class) : void
      {
         _labelClass = value;
      }
      
      public function set type(value:uint) : void
      {
         this._type = value;
         this.showArrow();
      }

      public function set missionMan(value:Boolean) : void
      {
         if(value != this._missionMan)
         {
            this._missionMan = value;
            this.showArrow();
         }
      }

      private function showArrow() : void
      {
         this.icon.gotoAndStop(this._missionMan ? 1 : this._type + 1);
         this._swing = null;
         // another frame's arrow: a frozen one stays blue, a tag's in its colour
         if(this._frozen || this._tag != null)
         {
            this.applyIconColour();
         }
      }

      public function set iconColour(value:ColorTransform) : void
      {
         this._iconColour = value;
         this.applyIconColour();
      }
      
      public function set label(value:String) : void
      {
         if(value)
         {
            if(!this._labelRenderer)
            {
               _labelRenderer = new _labelClass();
            }
            this._labelRenderer.autoSize = TextFieldAutoSize.LEFT;
            this._labelRenderer.text = value;
            addChild(this._labelRenderer);
            this._labelRenderer.validateNow();
            this._labelRenderer.x = this.icon.x + this.icon.width + _labelShift;
            this._labelRenderer.y = this.textField.y - this._labelRenderer.height - _labelShift;
         }
         else if(this._labelRenderer)
         {
            removeChild(this._labelRenderer);
            _labelRenderer = null;
         }
      }
      
      // The name's own colour (the team's, as the game sends it).
      public function set nameColor(value:uint) : void
      {
         this._nameColor = value;
         this.applyNameColor();
      }

      public function set waits(value:Boolean) : void
      {
         this._waits = value;
         if(this.textField == null)
         {
            return;
         }
         if(value && this._bars == null)
         {
            var high:Number = BARS_HIGH * this.nameSize;
            var wide:Number = BAR_WIDE * this.nameSize;
            var gap:Number = BAR_GAP * this.nameSize;
            this._bars = new Shape();
            this._bars.graphics.beginFill(0xFFFFFF);
            this._bars.graphics.drawRect(0,0,wide,high);
            this._bars.graphics.drawRect(wide + gap,0,wide,high);
            this._bars.graphics.endFill();
            this._bars.filters = MissionMarker.edge();
            addChild(this._bars);
         }
         if(this._bars != null)
         {
            this.showWithName();
            this.placeBars();
         }
      }

      public function set named(value:Boolean) : void
      {
         this._named = value;
         this.showTag();
      }

      public function set neutral(value:Boolean) : void
      {
         this._neutral = value;
         this.showTag();
      }

      // Of a named friend: left behind, near (mission_friends).
      public function sees(behind:Boolean, near:Boolean) : void
      {
         this._behind = behind;
         this._near = near;
         this.showWithName();
      }

      // Whether the name is the mission's: a tag of its own in the panel's letters.
      public function get tagged() : Boolean
      {
         return this._tag != null;
      }

      // Whether his is the name of a mate of the squad who lies fallen.
      public function get fallen() : Boolean
      {
         return this._tag != null && this._seconds >= 0;
      }
      // The name that shows now, as it stands with nothing in the way, in `space`'s coordinates, the bars over it
      // too; null: none shows.
      public function nameOn(space:DisplayObject) : Rectangle
      {
         var field:TextField = this._tag != null ? this._tag : this.textField;
         if(field == null || !field.visible || this._tag == null && field.alpha == 0 && !this._faded || field.text.length == 0)
         {
            return null;
         }
         var home:Point = this.homeOf(field);
         var left:Number = home.x + (field.width - field.textWidth) / 2;
         var box:Rectangle = new Rectangle(left,home.y + 2,field.textWidth,field.textHeight);
         if(this._bars != null && this._bars.visible)
         {
            box = box.union(new Rectangle(this._bars.x,this._bars.y - this._moved.y,this._bars.width,this._bars.height));
         }
         return onto(space,box);
      }

      // As far as the arrow's parts have reached, in `space`'s coordinates; null: none. A name keeps off all of it,
      // so that it stands still while the arrow moves.
      public function arrowOn(space:DisplayObject) : Rectangle
      {
         if(this.icon == null || !this.icon.visible)
         {
            return null;
         }
         for(var i:int = 0; i < this.icon.numChildren; i++)
         {
            var part:DisplayObject = this.icon.getChildAt(i);
            if(part != null && part.visible)
            {
               var more:Rectangle = part.getBounds(this);
               this._swing = this._swing == null ? more : this._swing.union(more);
            }
         }
         return this._swing != null ? onto(space,this._swing) : null;
      }
      // The words over him (the name, the bars) away while something is over the world (the Tab sheet), or back.
      public function cover(on:Boolean) : void
      {
         if(this.textField != null && this._tag == null && (on ? this.textField.alpha > 0 : this._faded))
         {
            this.textField.alpha = on ? 0 : 1;
         }
         this._faded = on;
         for each(var words:DisplayObject in [this._tag,this._bars,this._labelRenderer])
         {
            if(words != null)
            {
               words.alpha = on ? 0 : 1;
            }
         }
      }
      // The name (and the bars over it) so far from where it stands with nothing in the way, in `space`'s pixels.
      public function moveName(dx:Number, dy:Number, shown:Number) : void
      {
         var field:TextField = this._tag != null ? this._tag : this.textField;
         if(field == null || dx == 0 && dy == 0 && shown == 1 && this._moved.x == 0 && this._moved.y == 0 && field.alpha == 1)
         {
            return;
         }
         var home:Point = this.homeOf(field);
         this._moved.x = Math.round(dx) / this.scaleX;
         this._moved.y = Math.round(dy) / this.scaleY;
         field.x = home.x + this._moved.x;
         field.y = home.y + this._moved.y;
         if(this._tag != null || this.textField.alpha > 0 || this._faded)
         {
            field.alpha = shown;
            this._faded = shown < 1;
         }
         if(this._bars != null)
         {
            this._bars.alpha = shown;
         }
         this.placeBars();
      }

      private function homeOf(field:TextField) : Point
      {
         if(field == this._tag)
         {
            return new Point(field.x - this._moved.x,field.y - this._moved.y);
         }
         if(this._fieldHome == null)
         {
            this._fieldHome = new Point(field.x,field.y);
         }
         // the field sizes itself about its middle as the name changes
         return new Point(field.x - this._moved.x,this._fieldHome.y);
      }

      private function onto(space:DisplayObject, box:Rectangle) : Rectangle
      {
         var from:Point = space.globalToLocal(this.localToGlobal(box.topLeft));
         var to:Point = space.globalToLocal(this.localToGlobal(box.bottomRight));
         return new Rectangle(from.x,from.y,to.x - from.x,to.y - from.y);
      }

      // He lies with `seconds` left, 0 once they are over while he is helped; `unit`: the word for seconds. Below
      // 0: he does not lie.
      public function fall(seconds:int, unit:String) : void
      {
         this._seconds = seconds;
         this._secondsUnit = unit;
         this.showTag();
      }

      private function showTag() : void
      {
         if(this.textField == null)
         {
            return;
         }
         if(this._seconds < 0 && !this._named && !this._neutral)
         {
            if(this._tag != null)
            {
               removeChild(this._tag);
               this._tag = null;
               this.moveName(0,0,1);
               this.textField.alpha = 1;
               this.applyIconColour();
               this.placeBars();
            }
            return;
         }
         if(this._tag == null)
         {
            this._tag = MissionMarker.letters(this.nameSize,NAMED_COLOR);
            addChild(this._tag);
            this.textField.alpha = 0;
         }
         var format:TextFormat = this._tag.defaultTextFormat;
         format.size = (this._seconds < 0 ? NAMED_SIZE : 1) * this.nameSize;
         format.color = this.tagColor;
         this._tag.defaultTextFormat = format;
         this.applyIconColour();
         this.writeTag();
         this.showWithName();
      }

      private function get tagColor() : uint
      {
         if(this._seconds >= 0)
         {
            return FALLEN_COLOR;
         }
         return this._neutral ? NEUTRAL_COLOR : NAMED_COLOR;
      }

      // A fallen mate's tag stays. A neutral's comes and goes as the game's own name does under it, which the game
      // shows while the player looks at him; so does a friend's while he is near, and it stays while he is left
      // behind. The bars of one who waits go with it.
      private function showWithName() : void
      {
         if(this._tag != null)
         {
            this._tag.visible = this._seconds >= 0
               || (this._neutral ? this.textField.visible : this._behind || this._near && this.textField.visible);
         }
         if(this._bars != null)
         {
            this._bars.visible = this._waits && (this._tag == null || this._tag.visible);
         }
      }

      // The name, a fallen one's with the seconds behind it; while that is too wide, the name loses its last letter
      // and ends in three dots.
      private function writeTag() : void
      {
         var name:String = this.textField.text;
         var left:String = this._seconds > 0 ? " " + this._seconds + " " + this._secondsUnit : "";
         this._tag.text = name + left;
         for(var kept:int = name.length - 1; this._tag.width > TAG_WIDEST * this.nameSize && kept > 0; kept--)
         {
            this._tag.text = name.substr(0,kept) + "\u2026" + left;
         }
         this._tag.x = -Math.round(this._tag.width / 2) + this._moved.x;
         // a quarter of a letter below the name's own line, right over the arrow
         var line:Number = this._fieldHome != null ? this._fieldHome.y : this.textField.y;
         this._tag.y = line + this.textField.height - this._tag.height + this.nameSize / 4 + this._moved.y;
         this.placeBars();
      }

      // Over the name: the tag's letters begin a little under its top, the thin tag's at its own.
      private function placeBars() : void
      {
         if(this._bars != null)
         {
            this._bars.x = -(BAR_WIDE + BAR_GAP / 2) * this.nameSize + this._moved.x;
            this._bars.y = (this._tag != null ? this._tag.y + this.nameSize / 6 : this.textField.y) - BARS_HIGH * this.nameSize;
         }
      }

      private function get nameSize() : Number
      {
         return Number(this.textField.defaultTextFormat.size);
      }

      public function setName(value:String) : void
      {
         if(this.textField.text != value)
         {
            this.textField.text = value;
            if(this._tag != null)
            {
               this.writeTag();
            }
         }
         if(this._frozen)
         {
            this.applyNameColor();
         }
      }

      public function set frozen(value:Boolean) : void
      {
         if(value == this._frozen)
         {
            return;
         }
         this._frozen = value;
         this.applyNameColor();
         this.applyIconColour();
      }

      protected function applyNameColor() : void
      {
         if(this.textField)
         {
            this.textField.textColor = this._frozen ? FROZEN_COLOR : this._nameColor;
         }
      }

      // The arrow takes the ice blue while frozen or its tag's colour, its alpha the game's; else the game's
      // colour, or none. The dark shadow under it keeps its own colours, as in the stock movie.
      protected function applyIconColour() : void
      {
         var colour:ColorTransform = this._iconColour != null ? this._iconColour : new ColorTransform();
         if(this._frozen || this._tag != null)
         {
            var marked:ColorTransform = new ColorTransform();
            marked.color = this._frozen ? FROZEN_COLOR : this.tagColor;
            marked.alphaMultiplier = colour.alphaMultiplier;
            marked.alphaOffset = colour.alphaOffset;
            colour = marked;
         }
         var arrow:DisplayObject = this.arrowPart;
         if(arrow != null)
         {
            arrow.transform.colorTransform = colour;
         }
      }

      // Each frame of the icon has two parts named renderer, the arrow over its shadow (icon.renderer names
      // one of them only): the arrow is the upper one. Null while the frame's parts are not made yet.
      private function get arrowPart() : DisplayObject
      {
         for(var i:int = this.icon == null ? -1 : this.icon.numChildren - 1; i >= 0; i--)
         {
            var part:DisplayObject = this.icon.getChildAt(i);
            if(part == null || part.name == "renderer")
            {
               return part;
            }
         }
         return null;
      }

      public function set glow(value:Boolean) : void
      {
         trace("set_glow::",value);
         if(!this.icon || !this.icon.glow)
         {
            return;
         }
         this.icon.glow.visible = value;
         this.icon.glow.gotoAndPlay(2);
      }
      
      public function set container(value:Boolean) : void
      {
         this._carrying = value;
         this.showCarryMark();
      }

      public function get carrying() : Boolean
      {
         return this._carrying;
      }

      public function set artefactCarry(value:Boolean) : void
      {
         this._artefactCarry = value;
         this.showCarryMark();
      }

      public function get artefactMarkShown() : Boolean
      {
         return this._artefactMark != null && this._artefactMark.visible;
      }

      // The battery's box, or in Artifact Hunt the artefact's orb where the box is.
      protected function showCarryMark() : void
      {
         if(this.icon_box)
         {
            this.icon_box.visible = this._carrying && !this._artefactCarry;
         }
         if(this._artefactCarry && this._carrying && !this._artefactMark && this.icon_box)
         {
            var box:Rectangle = this.icon_box.getBounds(this);
            _artefactMark = new ArtefactMark(Math.max(box.width,box.height) / 2);
            this._artefactMark.x = box.x + box.width / 2;
            this._artefactMark.y = box.y + box.height / 2;
            addChild(this._artefactMark);
         }
         if(this._artefactMark)
         {
            this._artefactMark.visible = this._artefactCarry && this._carrying;
         }
      }
      
      public function set delay(value:uint) : void
      {
         this._tm.delay = value;
      }
      
      public function showName() : *
      {
         if(this._visibleTarget == true)
         {
            return;
         }
         _visibleTarget = true;
         if(!this.textField.visible)
         {
            this._tm.reset();
            this._tm.start();
            this._tm.addEventListener(TimerEvent.TIMER_COMPLETE,this.handleTimerShow);
         }
         else
         {
            this._tm.removeEventListener(TimerEvent.TIMER_COMPLETE,this.handleTimerHide);
         }
      }
      
      public function hideName() : *
      {
         if(this._visibleTarget == false)
         {
            return;
         }
         _visibleTarget = false;
         if(this.textField.visible)
         {
            this._tm.reset();
            this._tm.start();
            this._tm.addEventListener(TimerEvent.TIMER_COMPLETE,this.handleTimerHide);
         }
         else
         {
            this._tm.removeEventListener(TimerEvent.TIMER_COMPLETE,this.handleTimerShow);
         }
      }
      
      public function resetTimer() : void
      {
         if(this._tm.hasEventListener(TimerEvent.TIMER_COMPLETE))
         {
            this._tm.removeEventListener(TimerEvent.TIMER_COMPLETE,this.handleTimerShow);
            this._tm.removeEventListener(TimerEvent.TIMER_COMPLETE,this.handleTimerHide);
         }
      }
      
      protected function handleTimerShow(e:Event) : void
      {
         this._tm.removeEventListener(TimerEvent.TIMER_COMPLETE,this.handleTimerShow);
         this.textField.visible = true;
         this.showWithName();
      }
      
      protected function handleTimerHide(e:Event) : void
      {
         this._tm.removeEventListener(TimerEvent.TIMER_COMPLETE,this.handleTimerHide);
         this.textField.visible = false;
         this.showWithName();
      }
   }
}

