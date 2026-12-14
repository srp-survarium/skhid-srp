package survarium.buttons
{
   import flash.display.MovieClip;
   import flash.text.TextField;
   import scaleform.clik.constants.ConstrainMode;
   import scaleform.clik.utils.Constraints;
   
   public class ButtonItemBuy extends ButtonClick
   {
      
      public var textFieldValue:TextField;
      
      public var moneyIcon:MovieClip;
      
      protected var _value:Number = 0;
      
      protected var _moneyType:Number;
      
      protected var _buyState:Boolean = true;
      
      protected var statesBuy:Vector.<String> = Vector.<String>(["buy_"]);
      
      public function ButtonItemBuy()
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
      
      public function set buyState(param1:Boolean) : void
      {
         this._buyState = param1;
         invalidateState();
      }
      
      public function set money_type(param1:Number) : void
      {
         this._moneyType = param1;
         this.moneyIcon.gotoAndStop(param1 + 1);
      }
      
      public function get money_type() : Number
      {
         return this._moneyType;
      }
      
      override protected function updateText() : void
      {
         var _loc1_:Number = NaN;
         var _loc2_:Number = NaN;
         super.updateText();
         if(Boolean(this.textFieldValue) && Boolean(this.moneyIcon))
         {
            this.textFieldValue.defaultTextFormat = this.textFieldValue.getTextFormat();
            this.textFieldValue.text = this._value.toString();
            _loc1_ = this.textFieldValue.textWidth + 2 + this.moneyIcon.width;
            this.moneyIcon.x = (94 - _loc1_) / 2;
            this.moneyIcon.y = this.textFieldValue.y + 6;
            _loc2_ = this.moneyIcon.x + this.moneyIcon.width + 2;
            this.textFieldValue.width = width - _loc2_;
            this.textFieldValue.x = _loc2_;
         }
      }
      
      override protected function configUI() : void
      {
         super.configUI();
         if(!constraints)
         {
            constraints = new Constraints(this,ConstrainMode.COUNTER_SCALE);
         }
         constraintsDisabled = true;
         constraints.removeAllElements();
      }
      
      override protected function draw() : void
      {
         super.draw();
      }
      
      override protected function getStatePrefixes() : Vector.<String>
      {
         if(this._buyState == true)
         {
            return this.statesBuy;
         }
         return statesDefault;
      }
   }
}

