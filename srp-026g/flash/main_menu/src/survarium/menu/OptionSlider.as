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

      // The typed field's look (editable): the stock text input's (TextInputFriendName, the promo code's
      // field): its tiled background (backTx at its 0.51) behind the number, its thin white frame (0.5 px,
      // FIELD_FOCUSED focused as the stock one's), fainter at rest and on hover; none greyed.
      protected var _field:MovieClip;

      protected var _frame:Shape;

      protected var _greyed:Boolean = false;

      protected var _over:Boolean = false;

      protected static const FIELD_BACK:Number = 0.51;

      protected static const FIELD_REST:Number = 0.14;

      protected static const FIELD_OVER:Number = 0.26;

      protected static const FIELD_FOCUSED:Number = 0.4;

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
      // back. A click selects the whole value, so what is typed replaces it. An applied value moves the
      // slider and is its change (INDEX_CHANGE), as a drag is; the slider's moves show in the field. A greyed
      // slider's field looks greyed and takes no focus; the field takes no Tab. The field stays where the
      // stock value is (its place and baseline), the box drawn behind it.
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
         if(value)
         {
            field.maxChars = 6;
            field.restrict = "0-9.,";
            field.addEventListener(FocusEvent.FOCUS_IN,this.onTextFocusIn,false,0,true);
            field.addEventListener(KeyboardEvent.KEY_DOWN,this.onTextKey,false,0,true);
            field.addEventListener(FocusEvent.FOCUS_OUT,this.onTextFocusOut,false,0,true);
            field.addEventListener(MouseEvent.ROLL_OVER,this.onTextOver,false,0,true);
            field.addEventListener(MouseEvent.ROLL_OUT,this.onTextOut,false,0,true);
            this.makeField();
         }
         else
         {
            field.removeEventListener(FocusEvent.FOCUS_IN,this.onTextFocusIn);
            field.removeEventListener(KeyboardEvent.KEY_DOWN,this.onTextKey);
            field.removeEventListener(FocusEvent.FOCUS_OUT,this.onTextFocusOut);
            field.removeEventListener(MouseEvent.ROLL_OVER,this.onTextOver);
            field.removeEventListener(MouseEvent.ROLL_OUT,this.onTextOut);
            if(this._field != null)
            {
               removeChild(this._field);
               this._field = null;
            }
         }
      }

      // Greyed and inactive, or not: no drag, no typing, no focus, the field's frame out.
      public function set greyed(value:Boolean) : void
      {
         this._greyed = value;
         this.slider.enabled = !value;
         mouseChildren = !value;
         if(value && stage != null && stage.focus == this.textFieldValue)
         {
            stage.focus = null;
         }
         this.paintField();
      }

      // The box behind the value field: the stock input's background tile stretched over the field's
      // rectangle, its frame around it.
      protected function makeField() : void
      {
         var field:TextField = this.textFieldValue;
         var box:Rectangle = field.getBounds(this);
         this._field = new MovieClip();
         this._field.mouseEnabled = this._field.mouseChildren = false;
         var back:backTx = new backTx();
         back.scaleX = box.width / back.width;
         back.scaleY = box.height / back.height;
         back.alpha = FIELD_BACK;
         this._field.addChild(back);
         this._frame = new Shape();
         var g:Graphics = this._frame.graphics;
         g.lineStyle(0.5,0xFFFFFF,1);
         g.drawRect(0,0,box.width,box.height);
         this._field.addChild(this._frame);
         this._field.x = box.x;
         this._field.y = box.y;
         addChildAt(this._field,getChildIndex(field));
         this.paintField();
      }

      // The frame's strength: none greyed, the stock focused one's while typed into, fainter on hover and at
      // rest.
      protected function paintField() : void
      {
         if(this._frame == null)
         {
            return;
         }
         var focused:Boolean = stage != null && stage.focus == this.textFieldValue;
         this._frame.alpha = this._greyed ? 0 : (focused ? FIELD_FOCUSED : (this._over ? FIELD_OVER : FIELD_REST));
      }

      // The whole value selected at the focus, and again when the click that gave it ends (a click sets the
      // caret where it lands), so what is typed replaces it.
      protected function onTextFocusIn(e:Event) : void
      {
         this.selectAll();
         this.textFieldValue.addEventListener(MouseEvent.MOUSE_UP,this.onFocusClickEnd,false,0,true);
         this.paintField();
      }

      protected function onFocusClickEnd(e:Event) : void
      {
         this.textFieldValue.removeEventListener(MouseEvent.MOUSE_UP,this.onFocusClickEnd);
         this.selectAll();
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
            if(stage != null && stage.focus == this.textFieldValue)
            {
               stage.focus = null;
            }
         }
      }

      protected function onTextFocusOut(e:Event) : void
      {
         this.textFieldValue.removeEventListener(MouseEvent.MOUSE_UP,this.onFocusClickEnd);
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
