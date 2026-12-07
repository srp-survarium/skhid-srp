package survarium.player
{
   import flash.display.MovieClip;
   import flash.display.Sprite;
   import flash.geom.Rectangle;
   import flash.text.TextFieldAutoSize;
   import panel_fla.WeightContainer_44;
   import survarium.Util;

   // Owns both the number's state and its explanation; a kit update replaces
   // them together. An old exe's two-argument callback has no effect details.
   public class WeightIndicator
   {
      private var _widget:MovieClip;
      private var _tip:WeightTip;
      private var _current:Number;
      private var _maximum:Number;
      private var _effects:WeightEffects;
      // The kit's regeneration, then its movement speed: each its own indicator left of the
      // weight, the three boxes the same distance apart.
      private var _speed:KitStatIndicator;
      private var _regeneration:KitStatIndicator;
      private var _regenerationStat:RegenerationExplanation;
      // The kit's whole armour set, one line under the row from its first box's word to the
      // weight's right side (ArmourSet.summary: the set's name and its bonuses, which the numbers
      // above already have); a copy of the weight's symbol for its word's font, as the boxes'.
      // Hidden for a kit that wears no whole set.
      private var _setLine:WeightContainer_44;
      private var _setText:String;
      // The line's room: from its start to the weight box's right side.
      private var _setRoom:Number;
      // `left`: where the row's first box starts in the widget's parent.
      public function WeightIndicator(widget:MovieClip, left:Number)
      {
         _widget = widget;
         var box:Rectangle = KitStatIndicator.boxOf(widget);
         _setLine = new WeightContainer_44();
         _setLine.name = "set";
         _setLine.progress_indicator.visible = _setLine.textFieldValue.visible = false;
         _setLine.mouseEnabled = _setLine.mouseChildren = false;
         // Its word where the first box's word starts, as far under the boxes as the word is into one.
         _setLine.x = Math.round(left) + widget.x - box.x;
         _setLine.y = box.bottom;
         _setRoom = box.right - (widget.x - box.x) - _setLine.x - _setLine.textFieldLabel.x;
         _setLine.visible = false;
         widget.parent.addChildAt(_setLine,widget.parent.getChildIndex(widget));
         KitStatIndicator.evenSides(widget);
         _regeneration = new KitStatIndicator(widget,"regeneration",left);
         _speed = new KitStatIndicator(widget,"speed",(left + KitStatIndicator.boxOf(widget).x) / 2);
         var holder:Sprite = new Sprite();
         _tip = new WeightTip();
         _tip.graphics.beginFill(0,0.01);
         _tip.graphics.drawRect(0,0,widget.width,widget.height);
         _tip.graphics.endFill();
         holder.addChild(_tip);
         widget.addChild(holder);
         _tip.validateNow();
      }
      // `regeneration`: null until the exe gives the kit's modifiers.
      // `set`: the line of the kit's whole armour set, null for none.
      public function update(current:Number, maximum:Number, effects:WeightEffects, regeneration:RegenerationExplanation = null, set:String = null) : void
      {
         _current = current;
         _maximum = maximum;
         _effects = effects;
         _regenerationStat = regeneration;
         _setText = set;
         refresh();
      }
      public function refresh() : void
      {
         var style:String = _current >= _maximum ? "red" :
            _effects != null && _effects.slowsMovement ? WeightEffects.WARNING_STYLE : "highlight";
         _widget.textFieldValue.styleSheet = MainScene.textStyleSheet;
         _widget.textFieldValue.text = Util.styledChar(Util.fixed(_current,2,true),style) + " / " + Util.getNumberString(_maximum);
         _widget.progress_indicator.maximum = _maximum;
         _widget.progress_indicator.value = _current;
         _tip.updateEffects(_effects);
         _speed.update(_effects != null ? _effects.speedExplanation : null);
         _regeneration.update(_regenerationStat);
         _setLine.visible = _setText != null;
         if(_setText != null)
         {
            // One line, as wide as its text; a long one (many bonuses, a long language) narrowed to its room.
            _setLine.textFieldLabel.scaleX = 1;
            _setLine.textFieldLabel.wordWrap = false;
            _setLine.textFieldLabel.autoSize = TextFieldAutoSize.LEFT;
            KitStatIndicator.copy(_setLine.textFieldLabel,_widget.textFieldLabel,_setText,null);
            _setLine.textFieldLabel.scaleX = Math.min(1,_setRoom / _setLine.textFieldLabel.width);
         }
      }
   }
}
