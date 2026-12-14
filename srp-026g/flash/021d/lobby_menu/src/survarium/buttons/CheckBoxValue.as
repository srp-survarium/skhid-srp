package survarium.buttons
{
   import flash.display.MovieClip;
   import flash.external.ExternalInterface;
   import flash.text.TextField;
   import scaleform.clik.constants.ConstrainMode;
   import scaleform.clik.constants.InvalidationType;
   import scaleform.clik.controls.Button;
   import scaleform.clik.events.ButtonEvent;
   import scaleform.clik.utils.Constraints;
   import survarium.controls.UnfocusedCheckBox;
   
   public class CheckBoxValue extends UnfocusedCheckBox
   {
      
      public var textFieldValue:TextField;
      
      public var icon:MovieClip;
      
      public var textFieldDiscount:TextField;
      
      public var textFieldTime:TextField;
      
      public var btn_add_money:Button;
      
      protected var _value:Number;
      
      protected var _money_type:Number;
      
      public function CheckBoxValue()
      {
         super();
      }
      
      public function set value(param1:Number) : void
      {
         if(this._value == param1)
         {
            return;
         }
         this._value = param1;
         invalidateData();
      }
      
      public function get value() : Number
      {
         return this._value;
      }
      
      public function set money_type(param1:Number) : void
      {
         this._money_type = param1;
         this.icon.gotoAndStop(param1 + 1);
      }
      
      override protected function updateText() : void
      {
         if(_data)
         {
            this._value = _data.value;
            this.money_type = _data.money_type;
         }
         mouseChildren = true;
         this.textFieldValue.mouseEnabled = this.textFieldDiscount.mouseEnabled = textField.mouseEnabled = this.textFieldTime.mouseEnabled = this.icon.mouseEnabled = false;
         textField.defaultTextFormat = textField.getTextFormat();
         this.textFieldDiscount.defaultTextFormat = this.textFieldDiscount.getTextFormat();
         this.textFieldTime.defaultTextFormat = this.textFieldTime.getTextFormat();
         this.textFieldValue.defaultTextFormat = this.textFieldValue.getTextFormat();
         super.updateText();
         trace("CBV::updateText",textField,this.textFieldDiscount,this.textFieldTime,this.textFieldValue,this.icon);
         if(this.textFieldValue)
         {
            this.textFieldValue.text = this._value.toString();
         }
         if(this.textFieldDiscount)
         {
            this.textFieldDiscount.text = "";
         }
         if(this.textFieldTime)
         {
            this.textFieldTime.text = _data.value2;
         }
         if(Boolean(this.textFieldTime) && Boolean(textField))
         {
            this.textFieldTime.x = textField.x + textField.textWidth + 4;
         }
         if(Boolean(this.textFieldValue) && Boolean(this.icon))
         {
            this.icon.x = this.textFieldValue.x + this.textFieldValue.width - this.textFieldValue.textWidth - 18;
         }
      }
      
      public function get money_type() : Number
      {
         return this._money_type;
      }
      
      override protected function configUI() : void
      {
         super.configUI();
         if(!constraints)
         {
            constraints = new Constraints(this,ConstrainMode.COUNTER_SCALE);
         }
         if(constraints)
         {
            constraints.addElement("textFieldValue",this.textFieldValue,Constraints.RIGHT);
         }
         constraints.removeAllElements();
         constraintsDisabled = true;
         preventAutosizing = true;
         this.textFieldValue.defaultTextFormat = this.textFieldValue.getTextFormat();
         textField.defaultTextFormat = textField.getTextFormat();
      }
      
      private function OnButtonClick(param1:ButtonEvent) : void
      {
         ExternalInterface.call("go_to_store");
      }
      
      override protected function draw() : void
      {
         if(isInvalid(InvalidationType.DATA) && Boolean(_data))
         {
            enabled = _data.enabled;
         }
         super.draw();
         if(isInvalid(InvalidationType.SIZE))
         {
            if(constraints)
            {
               constraints.update(_width,_height);
            }
         }
      }
   }
}

