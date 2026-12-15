package survarium.buttons
{
   import flash.display.MovieClip;
   import flash.text.TextField;
   import scaleform.clik.constants.ConstrainMode;
   import scaleform.clik.constants.InvalidationType;
   import scaleform.clik.utils.Constraints;
   
   public class ButtonValue extends ButtonClick
   {
      
      public var textFieldValue:TextField;
      
      public var icon:MovieClip;
      
      protected var _value:Number;
      
      protected var _money_type:Number;
      
      public function ButtonValue()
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
         super.updateText();
         this.textFieldValue.text = this._value.toString();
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
      }
      
      override protected function draw() : void
      {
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

