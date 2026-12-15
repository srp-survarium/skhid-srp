package survarium.controls
{
   import flash.text.TextField;
   import scaleform.clik.constants.InvalidationType;
   import scaleform.clik.controls.OptionStepper;
   import scaleform.clik.events.ComponentEvent;
   import scaleform.clik.utils.Constraints;
   
   public class OptionStepperCyclic extends OptionStepper
   {
      
      protected var _cyclic:Boolean = false;
      
      protected var _label:String = "defLabel";
      
      public var textField2:TextField;
      
      public function OptionStepperCyclic()
      {
         super();
      }
      
      public function get cyclic() : Boolean
      {
         return this._cyclic;
      }
      
      public function set cyclic(param1:Boolean) : void
      {
         this._cyclic = false;
      }
      
      override protected function configUI() : void
      {
         super.configUI();
         if(!_constraintsDisabled)
         {
            constraints.addElement("textField2",this.textField2,Constraints.RIGHT);
         }
         nextBtn.enabled = _newSelectedIndex + 1 < dataProvider.length;
         prevBtn.enabled = _newSelectedIndex > 0;
      }
      
      override public function set selectedIndex(param1:int) : void
      {
         super.selectedIndex = param1;
         nextBtn.enabled = param1 + 1 < dataProvider.length;
         prevBtn.enabled = param1 > 0;
         this.updateLabel();
      }
      
      public function set label(param1:String) : void
      {
         this._label = param1;
         this.updateLabel();
      }
      
      public function get label() : String
      {
         return this._label;
      }
      
      override protected function draw() : void
      {
         if(isInvalid(InvalidationType.SELECTED_INDEX))
         {
            updateSelectedIndex();
         }
         if(isInvalid(InvalidationType.STATE))
         {
            if(_newFrame)
            {
               gotoAndPlay(_newFrame);
               _newFrame = null;
            }
            updateAfterStateChange();
            dispatchEvent(new ComponentEvent(ComponentEvent.STATE_CHANGE));
            invalidate(InvalidationType.DATA);
         }
         if(isInvalid(InvalidationType.DATA))
         {
            refreshData();
         }
      }
      
      override protected function updateLabel() : void
      {
         if(textField != null)
         {
            textField.text = this._label;
         }
         if(selectedItem == null)
         {
            return;
         }
         if(this.textField2 != null)
         {
            this.textField2.text = itemToLabel(selectedItem);
         }
      }
   }
}

