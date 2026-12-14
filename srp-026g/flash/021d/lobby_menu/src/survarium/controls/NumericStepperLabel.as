package survarium.controls
{
   import flash.display.MovieClip;
   import flash.text.TextField;
   import scaleform.clik.utils.Constraints;
   
   public class NumericStepperLabel extends NumericStepperSrv
   {
      
      public var icon:MovieClip;
      
      public var textFieldLabel:TextField;
      
      protected var _label:String;
      
      public function NumericStepperLabel()
      {
         super();
      }
      
      public function set label(param1:String) : void
      {
         if(this._label == param1)
         {
            return;
         }
         this._label = param1;
         invalidateData();
      }
      
      override protected function configUI() : void
      {
         super.configUI();
         constraints.addElement("textFieldLabel",this.textFieldLabel,Constraints.RIGHT);
      }
      
      override protected function updateLabel() : void
      {
         super.updateLabel();
         this.textFieldLabel.text = this._label;
      }
   }
}

