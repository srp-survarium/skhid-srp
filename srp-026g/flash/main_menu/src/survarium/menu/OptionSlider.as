package survarium.menu
{
   import flash.display.MovieClip;
   import flash.events.Event;
   import flash.events.FocusEvent;
   import flash.events.KeyboardEvent;
   import flash.events.MouseEvent;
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

      protected var _defaultValue:Number = 1;

      protected var _editable:Boolean = false;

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

      // The value field typed into (docs/notes/mouse-options.md): Enter or leaving the field applies the
      // number typed (a decimal comma as a point, the format's "x" left out), held to the slider's range
      // and rounded to 0.01; a text that is no number puts the shown value back. An applied value moves
      // the slider and is its change (INDEX_CHANGE), as a drag is; the slider's moves show in the field.
      // A greyed slider (its mouseChildren off) takes no typing; the field takes no Tab.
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
         }
         else
         {
            field.removeEventListener(FocusEvent.FOCUS_IN,this.onTextFocusIn);
            field.removeEventListener(KeyboardEvent.KEY_DOWN,this.onTextKey);
            field.removeEventListener(FocusEvent.FOCUS_OUT,this.onTextFocusOut);
         }
      }

      // The whole value selected, so what is typed replaces it.
      protected function onTextFocusIn(e:Event) : void
      {
         this.textFieldValue.setSelection(0,this.textFieldValue.length);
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
         this.applyText();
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
         var value:Number = hundredths(Math.max(this.slider.minimum,Math.min(this.slider.maximum,typed)));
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
