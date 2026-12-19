package survarium.menu
{
   import flash.display.Graphics;
   import flash.display.MovieClip;
   import flash.display.Shape;
   import flash.events.Event;
   import flash.events.FocusEvent;
   import flash.events.KeyboardEvent;
   import flash.events.MouseEvent;
   import flash.geom.Rectangle;
   import flash.text.TextField;
   import flash.text.TextFieldType;
   import flash.ui.Keyboard;
   import scaleform.clik.controls.Button;
   import scaleform.clik.controls.Slider;
   import scaleform.clik.events.ButtonEvent;
   import scaleform.clik.events.IndexEvent;
   import scaleform.clik.events.SliderEvent;
   import scaleform.gfx.Extensions;
   import scaleform.gfx.FocusManager;
   import scaleform.gfx.MouseEventEx;

   public class OptionSlider extends MovieClip
   {

      public var textField:TextField;

      public var textFieldValue:TextField;

      public var slider:Slider;

      public var checkBox:Button;

      // How the value field shows a value (srp's sliders: "x1.25"); null: the number itself, to its
      // hundredths.
      public var format:Function = null;

      // What a typed value is rounded to (the exe's positions: Key hold time's 0.05).
      public var typedStep:Number = 0.01;

      protected var _defaultValue:Number = 1;

      protected var _editable:Boolean = false;

      // The typed field's look (editable), drawn in vector so it needs nothing of the movie's library: the
      // stock text input's (TextInputFriendName, the promo code's field: backTx, black at 0.80 drawn at
      // 0.51) dark fill behind the number, at a lower contrast so it reads as part of the row, and a hairline
      // frame, brighter on hover and focused; none greyed.
      protected var _back:Shape;

      protected var _frame:Shape;

      protected var _greyed:Boolean = false;

      protected var _over:Boolean = false;

      protected static const FIELD_BACK:Number = 0.32;

      protected static const FIELD_REST:Number = 0.1;

      protected static const FIELD_OVER:Number = 0.2;

      protected static const FIELD_FOCUSED:Number = 0.34;

      public function OptionSlider()
      {
         super();
         this.slider.addEventListener(SliderEvent.VALUE_CHANGE,this.onSliderChange);
         this.slider.thumb.addEventListener(ButtonEvent.CLICK,this.onSliderThumbClick);
         this.textFieldValue.doubleClickEnabled = true;
         this.textFieldValue.addEventListener(MouseEvent.DOUBLE_CLICK,this.resetScreenAdjust,false,0,true);
      }

      [Inspectable(defaultValue="false")]
      public function get editable() : Boolean
      {
         return this._editable;
      }

      // The value field typed into (docs/notes/mouse-options.md), in the stock input field's look: Enter or
      // leaving the field applies the number typed (a decimal comma as a point, the format's "x" left out),
      // held to the slider's range and rounded to `typedStep`; a text that is no number puts the shown value
      // back. A press on it gives it the focus as CLIK's TextInput gives its field (in the game Scaleform's
      // FocusManager: CLIK's FocusHandler refuses a text field the focus a press would give it, and the field
      // would take the pointer and keep it) and selects the whole value, so what is typed replaces it. An
      // applied value moves the slider and is its change (INDEX_CHANGE), as a drag is; the slider's moves show
      // in the field. A greyed slider's field looks greyed and takes no focus; the field takes no Tab. The
      // field stays where the stock value is (its place and baseline), the box drawn behind it.
      public function set editable(value:Boolean) : void
      {
         if(value == this._editable)
         {
            return;
         }
         this._editable = value;
         var field:TextField = this.textFieldValue;
         field.type = value ? TextFieldType.INPUT : TextFieldType.DYNAMIC;
         field.selectable = field.mouseEnabled = value;
         field.tabEnabled = false;
         var listeners:Array = [[MouseEvent.MOUSE_DOWN,this.onTextPress],[FocusEvent.FOCUS_IN,this.onTextFocusIn],
            [KeyboardEvent.KEY_DOWN,this.onTextKey],[FocusEvent.FOCUS_OUT,this.onTextFocusOut],
            [MouseEvent.ROLL_OVER,this.onTextOver],[MouseEvent.ROLL_OUT,this.onTextOut]];
         for each(var listener:Array in listeners)
         {
            if(value)
            {
               field.addEventListener(listener[0],listener[1],false,0,true);
            }
            else
            {
               field.removeEventListener(listener[0],listener[1]);
            }
         }
         if(value)
         {
            field.maxChars = 6;
            field.restrict = "0-9.,";
            this.makeField();
         }
         else if(this._back != null)
         {
            removeChild(this._back);
            removeChild(this._frame);
            this._back = this._frame = null;
         }
      }

      // The label as wide as the row (to its value's box's right edge): a long translation is not cut at the
      // stock field's 169 px.
      public function spanLabel() : void
      {
         this.textField.width = this.textFieldValue.getBounds(this).right - this.textField.x;
      }

      // Greyed and inactive, or not: no drag, no typing, no focus, the field's frame out.
      public function set greyed(value:Boolean) : void
      {
         this._greyed = value;
         this.slider.enabled = !value;
         mouseChildren = !value;
         if(value && this.focused)
         {
            stage.focus = null;
         }
         this.paintField();
      }

      // The box behind the value field over the field's own rectangle: its fill, and its frame on a pixel
      // line inside it. Shapes: nothing of them takes the pointer.
      protected function makeField() : void
      {
         var field:TextField = this.textFieldValue;
         var box:Rectangle = field.getBounds(this);
         this._back = new Shape();
         var g:Graphics = this._back.graphics;
         g.beginFill(0x000000,1);
         g.drawRect(0,0,Math.round(box.width),Math.round(box.height));
         g.endFill();
         this._back.alpha = FIELD_BACK;
         this._frame = new Shape();
         g = this._frame.graphics;
         g.lineStyle(1,0xFFFFFF,1,true);
         g.drawRect(0.5,0.5,Math.round(box.width) - 1,Math.round(box.height) - 1);
         for each(var part:Shape in [this._back,this._frame])
         {
            part.x = Math.round(box.x);
            part.y = Math.round(box.y);
            addChildAt(part,getChildIndex(field));
         }
         this.paintField();
      }

      protected function get focused() : Boolean
      {
         return stage != null && stage.focus == this.textFieldValue;
      }

      // The frame's strength: none greyed, brightest while typed into, fainter on hover and at rest.
      protected function paintField() : void
      {
         if(this._frame == null)
         {
            return;
         }
         this._frame.alpha = this._greyed ? 0 : (this.focused ? FIELD_FOCUSED : (this._over ? FIELD_OVER : FIELD_REST));
      }

      // A press on the field: the focus given to it (Scaleform's FocusManager in the game, the stage's
      // elsewhere), the whole value selected, and again when the press ends (a press sets the caret where it
      // lands).
      protected function onTextPress(e:MouseEvent) : void
      {
         if(this._greyed)
         {
            return;
         }
         if(!this.focused)
         {
            if(Extensions.isScaleform)
            {
               FocusManager.setFocus(this.textFieldValue,e is MouseEventEx ? MouseEventEx(e).mouseIdx : 0);
            }
            else if(stage != null)
            {
               stage.focus = this.textFieldValue;
            }
         }
         this.selectAll();
         this.textFieldValue.addEventListener(MouseEvent.MOUSE_UP,this.onPressEnd,false,0,true);
         this.paintField();
      }

      protected function onPressEnd(e:Event) : void
      {
         this.textFieldValue.removeEventListener(MouseEvent.MOUSE_UP,this.onPressEnd);
         this.selectAll();
      }

      protected function onTextFocusIn(e:Event) : void
      {
         this.selectAll();
         this.paintField();
      }

      protected function selectAll() : void
      {
         this.textFieldValue.setSelection(0,this.textFieldValue.length);
      }

      protected function onTextOver(e:Event) : void
      {
         this._over = true;
         this.paintField();
      }

      protected function onTextOut(e:Event) : void
      {
         this._over = false;
         this.paintField();
      }

      protected function onTextKey(e:KeyboardEvent) : void
      {
         if(e.keyCode == Keyboard.ENTER)
         {
            this.applyText();
            if(this.focused)
            {
               stage.focus = null;
            }
         }
      }

      protected function onTextFocusOut(e:Event) : void
      {
         this.textFieldValue.removeEventListener(MouseEvent.MOUSE_UP,this.onPressEnd);
         this.applyText();
         this.paintField();
      }

      // The typed value applied, or the shown one put back.
      protected function applyText() : void
      {
         var text:String = this.textFieldValue.text.split(",").join(".").replace(/^\s*x/i,"");
         var typed:Number = /\d/.test(text) ? Number(text) : NaN;
         if(isNaN(typed))
         {
            this.showValue();
            return;
         }
         var held:Number = Math.max(this.slider.minimum,Math.min(this.slider.maximum,typed));
         var value:Number = hundredths(Math.round(held / this.typedStep) * this.typedStep);
         if(value == this.slider.position)
         {
            this.showValue();
            return;
         }
         this.selectedIndex = value;
         dispatchEvent(new IndexEvent(IndexEvent.INDEX_CHANGE));
      }

      private function onSliderThumbClick(e:ButtonEvent) : void
      {
         trace("thumbClicked",this.slider.thumb,this.textFieldValue.type,this.textFieldValue.selectable,this.textFieldValue.mouseEnabled);
      }

      // A double click on the value puts the default back; a field typed into selects its word instead.
      protected function resetScreenAdjust(e:Event) : void
      {
         if(!this._editable && this.slider.value != this._defaultValue)
         {
            this.slider.value = this._defaultValue;
         }
      }

      public function set defaultValue(value:Number) : void
      {
         _defaultValue = hundredths(value);
      }

      public function get selectedIndex() : Number
      {
         return this.slider.position;
      }

      public function set label(value:String) : void
      {
         if(this.textField)
         {
            this.textField.text = value;
         }
      }

      public function get value() : Number
      {
         return this.slider.value;
      }

      public function set dataProvider(value:Object) : void
      {
         this.slider.maximum = value.maximum;
         this.slider.minimum = value.minimum;
         value.snapInterval = hundredths(value.snapInterval);
         this.slider.snapInterval = value.snapInterval;
         this.slider.invalidateData();
      }

      public function set selectedIndex(value:Number) : void
      {
         if(this.slider)
         {
            this.slider.position = hundredths(value);
            this.slider.invalidateData();
         }
         this.showValue();
      }

      protected function onSliderChange(e:SliderEvent) : void
      {
         this.showValue();
         dispatchEvent(new IndexEvent(IndexEvent.INDEX_CHANGE));
      }

      // The slider's value in the field, the format's or the number's own.
      public function showValue() : void
      {
         if(this.textFieldValue)
         {
            var shown:Number = hundredths(this.slider.position);
            this.textFieldValue.text = this.format != null ? this.format(shown) : String(shown);
         }
      }

      // A value to its hundredths, as the nearest double prints them ("1.39", not 139 x 0.01's
      // "1.3900000000000001").
      protected static function hundredths(value:Number) : Number
      {
         return Math.round(value * 100) / 100;
      }
   }
}
