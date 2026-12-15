package survarium.buttons
{
   import flash.text.TextField;
   import survarium.data.LocalizationData;
   
   public class ButtonPremium extends ButtonClick
   {
      
      public var textField2:TextField;
      
      public var textField3:TextField;
      
      protected var _stateIndex:uint = 0;
      
      protected var statesPremiumAvailable:Vector.<String> = Vector.<String>(["premium_"]);
      
      protected var statesPremiumWarning:Vector.<String> = Vector.<String>(["warning_"]);
      
      public function ButtonPremium()
      {
         super();
      }
      
      public function set stateIndex(param1:uint) : void
      {
         this._stateIndex = param1;
         setState(_state);
         invalidateState();
      }
      
      override protected function updateText() : void
      {
         if(this.textField2)
         {
            this.textField2.defaultTextFormat = this.textField2.getTextFormat();
            this.textField2.text = "";
         }
         if(textField)
         {
            textField.defaultTextFormat = textField.getTextFormat();
            textField.text = LocalizationData.getName(this._stateIndex == 0 ? "premium_button_advert" : "premium");
         }
         if(this.textField3)
         {
            this.textField3.defaultTextFormat = this.textField3.getTextFormat();
            this.textField3.text = _label;
         }
      }
      
      override protected function getStatePrefixes() : Vector.<String>
      {
         if(this._stateIndex == 0)
         {
            return statesDefault;
         }
         if(this._stateIndex == 1)
         {
            return this.statesPremiumAvailable;
         }
         return this.statesPremiumWarning;
      }
   }
}

